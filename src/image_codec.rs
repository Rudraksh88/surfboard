//! The raster formats the host accepts for icons (PNG, JPEG, WebP), decoded
//! to straight RGBA8, and PNG out (docs/gtk-free-host.md). The codec crates
//! are used directly rather than through `image`, whose features the
//! workspace unifies with the stacks adapter's (AVIF through libdav1d) and
//! which would link them into the host.
//!
//! 16-bit PNG channels are cut to their high byte, as libpng's `strip_16`
//! did for gdk-pixbuf.

/// Decoded rasters are refused past this many px a side.
const MAX_SOURCE_PX: u32 = 8192;

/// Whether `bytes` start like one of the accepted raster formats; anything
/// else is tried as SVG, as gdk-pixbuf sniffed by content.
pub fn is_raster(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
}

/// Width, height and straight RGBA8.
pub fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.starts_with(b"\x89PNG") {
        decode_png(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        decode_jpeg(bytes)
    } else {
        decode_webp(bytes)
    }
}

fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width > MAX_SOURCE_PX || height > MAX_SOURCE_PX {
        return None;
    }
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    let data = &buffer[..frame.buffer_size()];
    let pixels = (width * height) as usize;
    let rgba = match frame.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.chunks_exact(3).flat_map(|px| [px[0], px[1], px[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|px| [px[0], px[0], px[0], px[1]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    (rgba.len() == pixels * 4).then_some((width, height, rgba))
}

fn decode_jpeg(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(MAX_SOURCE_PX as usize)
        .set_max_height(MAX_SOURCE_PX as usize);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let rgba = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (width, height) = (info.width as u32, info.height as u32);
    (rgba.len() == (width * height * 4) as usize).then_some((width, height, rgba))
}

fn decode_webp(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions();
    if width > MAX_SOURCE_PX || height > MAX_SOURCE_PX {
        return None;
    }
    let mut buffer = vec![0; decoder.output_buffer_size()?];
    decoder.read_image(&mut buffer).ok()?;
    let rgba = if decoder.has_alpha() {
        buffer
    } else {
        buffer.chunks_exact(3).flat_map(|px| [px[0], px[1], px[2], 255]).collect()
    };
    Some((width, height, rgba))
}

/// Straight RGBA8 as a PNG.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(out)
}

/// Bilinear enlargement of straight RGBA8, for raster bytes under a vector's
/// name (gdk-pixbuf's loader enlarged them bilinearly).
pub fn enlarge(rgba: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    let sample = |x: f64, max: u32| x.clamp(0.0, (max - 1) as f64);
    for y in 0..dh {
        let fy = sample((y as f64 + 0.5) * sh as f64 / dh as f64 - 0.5, sh);
        let (y0, ty) = (fy.floor() as u32, fy - fy.floor());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..dw {
            let fx = sample((x as f64 + 0.5) * sw as f64 / dw as f64 - 0.5, sw);
            let (x0, tx) = (fx.floor() as u32, fx - fx.floor());
            let x1 = (x0 + 1).min(sw - 1);
            let px = |x: u32, y: u32, c: usize| rgba[((y * sw + x) * 4) as usize + c] as f64;
            for c in 0..4 {
                let top = px(x0, y0, c) * (1.0 - tx) + px(x1, y0, c) * tx;
                let bottom = px(x0, y1, c) * (1.0 - tx) + px(x1, y1, c) * tx;
                out[((y * dw + x) * 4) as usize + c] = (top * (1.0 - ty) + bottom * ty).round() as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trips_and_formats_are_sniffed() {
        let rgba: Vec<u8> = (0..6 * 4).flat_map(|i| [i as u8, 2, 3, 200]).collect();
        let png = encode_png(6, 4, &rgba).unwrap();
        assert!(is_raster(&png));
        assert_eq!(decode(&png).unwrap(), (6, 4, rgba));
        assert!(!is_raster(b"<svg xmlns='http://www.w3.org/2000/svg'/>"));
        assert!(is_raster(b"RIFF\0\0\0\0WEBPVP8 "));
        assert_eq!(enlarge(&[9, 9, 9, 255], 1, 1, 3, 2).len(), 3 * 2 * 4);
    }
}
