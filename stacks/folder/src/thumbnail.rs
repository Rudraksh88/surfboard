//! Decode one image and make its preview the way the Pillow adapter did:
//! a reduced-size JPEG decode, Pillow's thumbnail geometry and filters, EXIF
//! orientation applied last, RGBA out. Formats are recognised by content.

use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;
use std::sync::Mutex;

use image::codecs::jpeg::JpegDecoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgba, Rgba32FImage, RgbaImage};

/// Above this many pixels one decode runs at a time, so parallel workers do
/// not hold several huge rasters at once.
const LARGE_PIXELS: u64 = 8_000_000;
static LARGE: Mutex<()> = Mutex::new(());

/// Pillow's `thumbnail((edge, edge))` size, or None when the image already fits.
pub fn thumbnail_size(width: u32, height: u32, edge: u32) -> Option<(u32, u32)> {
    if edge >= width && edge >= height {
        return None;
    }
    let aspect = width as f64 / height as f64;
    let (mut x, mut y) = (edge, edge);
    // min(floor, ceil, key=...) keeps floor on ties; the result is at least 1.
    let round = |number: f64, key: &dyn Fn(f64) -> f64| {
        let (low, high) = (number.floor(), number.ceil());
        (if key(high) < key(low) { high } else { low }).max(1.0) as u32
    };
    if x as f64 / y as f64 >= aspect {
        let yf = y as f64;
        x = round(yf * aspect, &|n| (aspect - n / yf).abs());
    } else {
        let xf = x as f64;
        y = round(xf / aspect, &|n| if n == 0.0 { 0.0 } else { (aspect - xf / n).abs() });
    }
    Some((x, y))
}

/// The preview of `path`: at most `edge` square, oriented, RGBA.
pub fn make(path: &Path, edge: u32, max_pixels: u64) -> Result<RgbaImage, String> {
    let mut head = [0u8; 12];
    let read = File::open(path).and_then(|mut f| f.read(&mut head)).map_err(|e| e.to_string())?;
    let head = &head[..read];
    let (image, orientation) = if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        match jpeg(&bytes, edge, max_pixels) {
            Ok(decoded) => decoded,
            // CMYK and other layouts libjpeg-turbo will not convert to RGBA.
            Err(Refused::Codec(turbo)) => {
                general(Cursor::new(bytes), max_pixels).map_err(|e| format!("{turbo}; {e}"))?
            }
            Err(Refused::Size) => return Err("too large".into()),
        }
    } else if head.starts_with(b"icns") {
        (icns(path)?, Orientation::NoTransforms)
    } else {
        general(BufReader::new(File::open(path).map_err(|e| e.to_string())?), max_pixels)?
    };
    let mut preview = shrink(image, edge);
    preview.apply_orientation(orientation);
    Ok(preview.into_rgba8())
}

enum Refused {
    Size,
    Codec(String),
}

/// libjpeg-turbo with Pillow's `draft`: the largest DCT scale (1/8 to 1) that
/// keeps both sides at least `edge`.
fn jpeg(bytes: &[u8], edge: u32, max_pixels: u64) -> Result<(DynamicImage, Orientation), Refused> {
    let codec = |e: turbojpeg::Error| Refused::Codec(e.to_string());
    let mut decompressor = turbojpeg::Decompressor::new().map_err(codec)?;
    let header = decompressor.read_header(bytes).map_err(codec)?;
    let scale = (header.width as u32 / edge).min(header.height as u32 / edge);
    let factor = match scale {
        8.. => turbojpeg::ScalingFactor::ONE_EIGHTH,
        4..=7 => turbojpeg::ScalingFactor::ONE_QUARTER,
        2..=3 => turbojpeg::ScalingFactor::ONE_HALF,
        _ => turbojpeg::ScalingFactor::ONE,
    };
    let size = header.scaled(factor);
    if size.width as u64 * size.height as u64 > max_pixels {
        return Err(Refused::Size);
    }
    decompressor.set_scaling_factor(factor).map_err(codec)?;
    let mut image = turbojpeg::Image {
        pixels: vec![0u8; size.width * size.height * 4],
        width: size.width,
        pitch: size.width * 4,
        height: size.height,
        format: turbojpeg::PixelFormat::RGBA,
    };
    decompressor.decompress(bytes, image.as_deref_mut()).map_err(codec)?;
    let raster = RgbaImage::from_raw(size.width as u32, size.height as u32, image.pixels)
        .ok_or_else(|| Refused::Codec("bad raster".into()))?;
    let orientation = JpegDecoder::new(Cursor::new(bytes))
        .and_then(|mut d| d.orientation())
        .unwrap_or(Orientation::NoTransforms);
    Ok((DynamicImage::ImageRgba8(raster), orientation))
}

/// Everything else the `image` crate reads, first frame only.
fn general<R: std::io::BufRead + std::io::Seek>(reader: R, max_pixels: u64) -> Result<(DynamicImage, Orientation), String> {
    let reader = ImageReader::new(reader).with_guessed_format().map_err(|e| e.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (width, height) = decoder.dimensions();
    let pixels = width as u64 * height as u64;
    if pixels > max_pixels {
        return Err("too large".into());
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let _large = (pixels > LARGE_PIXELS).then(|| LARGE.lock().unwrap_or_else(|e| e.into_inner()));
    let image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    Ok((image, orientation))
}

/// The largest icon in an Apple icon family.
fn icns(path: &Path) -> Result<DynamicImage, String> {
    let family = icns::IconFamily::read(BufReader::new(File::open(path).map_err(|e| e.to_string())?))
        .map_err(|e| e.to_string())?;
    let kind = family
        .available_icons()
        .into_iter()
        .max_by_key(|t| t.pixel_width())
        .ok_or("no icons")?;
    let icon = family.get_icon_with_type(kind).map_err(|e| e.to_string())?;
    let icon = icon.convert_to(icns::PixelFormat::RGBA);
    RgbaImage::from_raw(icon.width(), icon.height(), icon.into_data().into_vec())
        .map(DynamicImage::ImageRgba8)
        .ok_or_else(|| "bad icon".into())
}

/// Pillow's thumbnail resize: an integer box reduce while the image is at
/// least twice the target (`reducing_gap`), then bicubic, all on
/// premultiplied alpha (Pillow resizes RGBA as RGBa).
fn shrink(image: DynamicImage, edge: u32) -> DynamicImage {
    let Some((x, y)) = thumbnail_size(image.width(), image.height(), edge) else {
        return image;
    };
    let rgba = image.into_rgba8();
    let factor_x = ((rgba.width() as f64 / x as f64 / 2.0) as u32).max(1);
    let factor_y = ((rgba.height() as f64 / y as f64 / 2.0) as u32).max(1);
    let reduced = reduce(&rgba, factor_x, factor_y);
    drop(rgba);
    let resized = image::imageops::resize(&reduced, x, y, FilterType::CatmullRom);
    DynamicImage::ImageRgba8(unpremultiply(&resized))
}

/// Box average over `fx` x `fy` blocks (partial blocks at the edges average
/// what they cover), into premultiplied floats.
fn reduce(image: &RgbaImage, fx: u32, fy: u32) -> Rgba32FImage {
    let (width, height) = image.dimensions();
    let (out_w, out_h) = (width.div_ceil(fx), height.div_ceil(fy));
    let mut out = Rgba32FImage::new(out_w, out_h);
    for oy in 0..out_h {
        for ox in 0..out_w {
            let mut sum = [0f32; 4];
            let mut count = 0f32;
            for y in oy * fy..((oy + 1) * fy).min(height) {
                for x in ox * fx..((ox + 1) * fx).min(width) {
                    let [r, g, b, a] = image.get_pixel(x, y).0;
                    let alpha = a as f32 / 255.0;
                    sum[0] += r as f32 / 255.0 * alpha;
                    sum[1] += g as f32 / 255.0 * alpha;
                    sum[2] += b as f32 / 255.0 * alpha;
                    sum[3] += alpha;
                    count += 1.0;
                }
            }
            out.put_pixel(ox, oy, Rgba(sum.map(|v| v / count)));
        }
    }
    out
}

fn unpremultiply(image: &Rgba32FImage) -> RgbaImage {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    RgbaImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b, a] = image.get_pixel(x, y).0;
        let a = a.clamp(0.0, 1.0);
        if a <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        Rgba([byte(r / a), byte(g / a), byte(b / a), byte(a)])
    })
}

/// PNG out, Pillow's default compression.
pub fn save_png(image: &RgbaImage, path: &Path) -> Result<(), String> {
    use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
    use image::ImageEncoder;
    let file = std::io::BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
    PngEncoder::new_with_quality(file, CompressionType::Default, PngFilter::Adaptive)
        .write_image(image.as_raw(), image.width(), image.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_match_pillow() {
        // Expected values printed by Pillow 12.2's Image.thumbnail((256, 256)).
        let cases = [
            ((900, 450), Some((256, 128))),
            ((2048, 1024), Some((256, 128))),
            ((160, 90), None),
            ((1000, 3), Some((256, 1))),
            ((3, 1000), Some((1, 256))),
            ((257, 256), Some((256, 255))),
            ((4032, 3024), Some((256, 192))),
            ((333, 1000), Some((85, 256))),
            ((256, 257), Some((255, 256))),
            ((255, 256), None),
        ];
        for ((w, h), expected) in cases {
            assert_eq!(thumbnail_size(w, h, 256), expected, "{w}x{h}");
        }
    }

    #[test]
    fn translucent_edges_keep_their_colour() {
        // Premultiplied resizing: a red square on transparency stays red at
        // its fading edge instead of darkening towards the transparent black.
        let image = RgbaImage::from_fn(600, 600, |x, _| if x < 300 { Rgba([255, 0, 0, 255]) } else { Rgba([0, 0, 0, 0]) });
        let small = shrink(DynamicImage::ImageRgba8(image), 256).into_rgba8();
        assert_eq!(small.dimensions(), (256, 256));
        for x in 0..256 {
            let [r, g, b, a] = small.get_pixel(x, 128).0;
            if a > 8 {
                assert!(r > 240 && g < 8 && b < 8, "x {x}: {:?}", (r, g, b, a));
            }
        }
    }
}
