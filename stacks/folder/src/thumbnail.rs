//! Decode one image and make its preview the way the Pillow adapter did:
//! a reduced-size JPEG decode, Pillow's thumbnail geometry and filters, the
//! orientation applied last, RGBA out. Formats are recognised by content;
//! size and orientation come from the container where it has them (`headers`).

use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{
    DynamicImage, ImageBuffer, ImageDecoder, ImageFormat, ImageReader, Pixel, Primitive, Rgba, Rgba32FImage,
    RgbaImage,
};

use crate::headers;

/// Above this many decoded pixels one image is worked on at a time, from its
/// decode through the reduce, so parallel workers never hold several large
/// rasters at once.
const LARGE_PIXELS: u64 = 8_000_000;
static LARGE: Mutex<()> = Mutex::new(());

/// A decoded image, its orientation, and the large-image turn if it took one.
struct Decoded {
    image: DynamicImage,
    orientation: Orientation,
    turn: Option<MutexGuard<'static, ()>>,
}

/// The large-image turn for a decode of `pixels`; an unknown size takes it.
fn turn(pixels: Option<u64>) -> Option<MutexGuard<'static, ()>> {
    pixels.is_none_or(|p| p > LARGE_PIXELS).then(|| LARGE.lock().unwrap_or_else(|e| e.into_inner()))
}

fn text(error: impl ToString) -> String {
    error.to_string()
}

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
    let mut file = BufReader::new(File::open(path).map_err(text)?);
    let mut head = [0u8; 12];
    let read = file.read(&mut head).map_err(text)?;
    let head = &head[..read];
    file.seek(SeekFrom::Start(0)).map_err(text)?;
    let decoded = if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        drop(file);
        jpeg(std::fs::read(path).map_err(text)?, edge, max_pixels)?
    } else if head.starts_with(b"icns") {
        Decoded { image: icns(file)?, orientation: Orientation::NoTransforms, turn: None }
    } else if head.starts_with(&[0, 0, 1, 0]) {
        ico(file, max_pixels)?
    } else if head.get(4..8) == Some(b"ftyp") {
        avif(file, max_pixels)?
    } else {
        general(file, None, max_pixels)?
    };
    let Decoded { image, orientation, turn } = decoded;
    let mut preview = shrink(image, edge);
    drop(turn);
    preview.apply_orientation(orientation);
    Ok(preview.into_rgba8())
}

/// libjpeg-turbo with Pillow's `draft`: the largest DCT scale (1/8 to 1) that
/// keeps both sides at least `edge`. The `image` crate decodes what it will
/// not: CMYK, and anything it fails on but truncation.
fn jpeg(bytes: Vec<u8>, edge: u32, max_pixels: u64) -> Result<Decoded, String> {
    let orientation = headers::jpeg_orientation(&bytes);
    let fallback = |bytes: Vec<u8>, reason: String| {
        general(Cursor::new(bytes), Some(ImageFormat::Jpeg), max_pixels)
            .map(|decoded| Decoded { orientation, ..decoded })
            .map_err(|e| format!("{reason}; {e}"))
    };
    let mut decompressor = turbojpeg::Decompressor::new().map_err(text)?;
    let header = match decompressor.read_header(&bytes) {
        Ok(header) => header,
        Err(error) => return fallback(bytes, error.to_string()),
    };
    if matches!(header.colorspace, turbojpeg::Colorspace::CMYK | turbojpeg::Colorspace::YCCK) {
        return fallback(bytes, "CMYK".into());
    }
    let scale = (header.width as u32 / edge).min(header.height as u32 / edge);
    let factor = match scale {
        8.. => turbojpeg::ScalingFactor::ONE_EIGHTH,
        4..=7 => turbojpeg::ScalingFactor::ONE_QUARTER,
        2..=3 => turbojpeg::ScalingFactor::ONE_HALF,
        _ => turbojpeg::ScalingFactor::ONE,
    };
    let size = header.scaled(factor);
    let pixels = size.width as u64 * size.height as u64;
    if pixels > max_pixels {
        return Err("too large".into());
    }
    let turn = turn(Some(pixels));
    decompressor.set_scaling_factor(factor).map_err(text)?;
    let mut image = turbojpeg::Image {
        pixels: vec![0u8; size.width * size.height * 4],
        width: size.width,
        pitch: size.width * 4,
        height: size.height,
        format: turbojpeg::PixelFormat::RGBA,
    };
    match decompressor.decompress(&bytes, image.as_deref_mut()) {
        Ok(()) => {}
        // Pillow refuses a truncated JPEG (an interrupted download): its
        // missing part would be cached as grey.
        Err(error) if error.to_string().contains("Premature end of JPEG file") => return Err(error.to_string()),
        // A warning libjpeg-turbo reports as failure ("Invalid SOS parameters
        // for sequential JPEG") or an error: the full-size decoder may cope.
        Err(error) => {
            drop(turn);
            return fallback(bytes, error.to_string());
        }
    }
    let raster = RgbaImage::from_raw(size.width as u32, size.height as u32, image.pixels).ok_or("bad raster")?;
    Ok(Decoded { image: DynamicImage::ImageRgba8(raster), orientation, turn })
}

/// Everything else the `image` crate reads, first frame only: by content,
/// or as `format`.
fn general<R: BufRead + Seek>(reader: R, format: Option<ImageFormat>, max_pixels: u64) -> Result<Decoded, String> {
    let reader = match format {
        Some(format) => ImageReader::with_format(reader, format),
        None => ImageReader::new(reader).with_guessed_format().map_err(text)?,
    };
    let mut decoder = reader.into_decoder().map_err(text)?;
    let (width, height) = decoder.dimensions();
    let pixels = width as u64 * height as u64;
    if pixels > max_pixels {
        return Err("too large".into());
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let turn = turn(Some(pixels));
    let image = DynamicImage::from_decoder(decoder).map_err(text)?;
    Ok(Decoded { image, orientation, turn })
}

/// An AVIF decodes its whole picture as its decoder is made, so the size
/// limit and the large-image turn go by the container's size first. The
/// orientation is the container's too (`irot`/`imir`, as Pillow reads it).
fn avif<R: BufRead + Seek>(mut reader: R, max_pixels: u64) -> Result<Decoded, String> {
    let header = headers::avif(&mut reader).ok_or("not an AVIF")?;
    let pixels = header.size.map(|(w, h)| u64::from(w) * u64::from(h));
    if pixels.is_some_and(|p| p > max_pixels) {
        return Err("too large".into());
    }
    let turn = turn(pixels);
    reader.seek(SeekFrom::Start(0)).map_err(text)?;
    let decoder = ImageReader::with_format(reader, ImageFormat::Avif).into_decoder().map_err(text)?;
    let (width, height) = decoder.dimensions();
    if width as u64 * height as u64 > max_pixels {
        return Err("too large".into());
    }
    let image = DynamicImage::from_decoder(decoder).map_err(text)?;
    Ok(Decoded { image, orientation: header.orientation, turn })
}

/// An ICO's largest image. A PNG one is decoded directly: the `image` crate
/// refuses PNG entries that are not RGBA.
fn ico<R: BufRead + Seek>(mut reader: R, max_pixels: u64) -> Result<Decoded, String> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(text)?;
    match headers::ico_png(&bytes) {
        Some(png) => general(Cursor::new(&bytes[png]), Some(ImageFormat::Png), max_pixels),
        None => general(Cursor::new(bytes), Some(ImageFormat::Ico), max_pixels),
    }
}

/// The largest icon in an Apple icon family.
fn icns<R: Read>(reader: R) -> Result<DynamicImage, String> {
    let family = icns::IconFamily::read(reader).map_err(text)?;
    let kind = family
        .available_icons()
        .into_iter()
        .max_by_key(|t| t.pixel_width())
        .ok_or("no icons")?;
    let icon = family.get_icon_with_type(kind).map_err(text)?;
    let icon = icon.convert_to(icns::PixelFormat::RGBA);
    RgbaImage::from_raw(icon.width(), icon.height(), icon.into_data().into_vec())
        .map(DynamicImage::ImageRgba8)
        .ok_or_else(|| "bad icon".into())
}

/// Pillow's thumbnail resize: an integer box reduce while the image is at
/// least twice the target (`reducing_gap`), then bicubic, all on
/// premultiplied alpha (Pillow resizes RGBA as RGBa). The reduce reads the
/// decoded pixels as they are: no full-size copy.
fn shrink(image: DynamicImage, edge: u32) -> DynamicImage {
    let Some((x, y)) = thumbnail_size(image.width(), image.height(), edge) else {
        return image;
    };
    let fx = ((image.width() as f64 / x as f64 / 2.0) as u32).max(1);
    let fy = ((image.height() as f64 / y as f64 / 2.0) as u32).max(1);
    let reduced = match &image {
        DynamicImage::ImageLuma8(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageLumaA8(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageRgb8(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageRgba8(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageLuma16(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageLumaA16(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageRgb16(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageRgba16(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageRgb32F(pixels) => reduce(pixels, fx, fy),
        DynamicImage::ImageRgba32F(pixels) => reduce(pixels, fx, fy),
        other => reduce(&other.to_rgba8(), fx, fy),
    };
    drop(image);
    let resized = image::imageops::resize(&reduced, x, y, FilterType::CatmullRom);
    DynamicImage::ImageRgba8(unpremultiply(&resized))
}

/// Box average over `fx` x `fy` blocks (partial blocks at the edges average
/// what they cover), into premultiplied floats.
fn reduce<P>(image: &ImageBuffer<P, Vec<P::Subpixel>>, fx: u32, fy: u32) -> Rgba32FImage
where
    P: Pixel,
    P::Subpixel: Into<f32>,
{
    let (width, height) = image.dimensions();
    let (out_w, out_h) = (width.div_ceil(fx), height.div_ceil(fy));
    let max: f32 = P::Subpixel::DEFAULT_MAX_VALUE.into();
    let mut out = Rgba32FImage::new(out_w, out_h);
    let mut sums = vec![[0f32; 4]; out_w as usize];
    let mut rows = image.rows();
    for oy in 0..out_h {
        sums.fill([0.0; 4]);
        let mut block_rows = 0;
        for row in rows.by_ref().take(fy as usize) {
            block_rows += 1;
            let (mut ox, mut left) = (0, fx);
            for pixel in row {
                let [r, g, b, a] = pixel.to_rgba().0.map(|v| v.into() / max);
                let sum = &mut sums[ox];
                sum[0] += r * a;
                sum[1] += g * a;
                sum[2] += b * a;
                sum[3] += a;
                left -= 1;
                if left == 0 {
                    (ox, left) = (ox + 1, fx);
                }
            }
        }
        for (ox, sum) in sums.iter().enumerate() {
            let columns = fx.min(width - ox as u32 * fx);
            let count = (columns * block_rows) as f32;
            out.put_pixel(ox as u32, oy, Rgba(sum.map(|v| v / count)));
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
    use crate::headers::tests::{exif, xmp};
    use image::codecs::jpeg::JpegEncoder;
    use image::codecs::png::PngEncoder;
    use image::{ImageEncoder, Rgb, RgbImage};
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("surfboard-thumbnail-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 600 x 300, red in its left quarter, blue elsewhere.
    fn marked() -> RgbImage {
        RgbImage::from_fn(600, 300, |x, _| if x < 150 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) })
    }

    /// A JPEG of `marked()` with `segment` (an APP1 payload) after SOI.
    fn jpeg(segment: Option<Vec<u8>>) -> Vec<u8> {
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, 95).encode_image(&marked()).unwrap();
        if let Some(data) = segment {
            let head = [&[0xFF, 0xE1][..], &(data.len() as u16 + 2).to_be_bytes(), &data].concat();
            bytes.splice(2..2, head);
        }
        bytes
    }

    fn red(pixel: &Rgba<u8>) -> bool {
        pixel[0] > 200 && pixel[2] < 60
    }

    #[test]
    fn jpeg_previews_follow_exif_then_xmp_orientation() {
        let root = temp("orientation");
        let cases = [(None, (256, 128)), (Some(exif(6)), (128, 256)), (Some(xmp("<x tiff:Orientation=\"8\"/>")), (128, 256))];
        for (i, (segment, size)) in cases.into_iter().enumerate() {
            let path = root.join(format!("{i}.jpg"));
            std::fs::write(&path, jpeg(segment)).unwrap();
            let preview = make(&path, 256, u64::MAX).unwrap();
            assert_eq!(preview.dimensions(), size, "case {i}");
            // The red quarter: left as taken, top after 6 (90° clockwise),
            // bottom after 8 (90° anticlockwise).
            let probe = [(10, 64), (64, 10), (64, 245)][i];
            assert!(red(preview.get_pixel(probe.0, probe.1)), "case {i}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn truncated_jpegs_are_refused_like_pillow() {
        let root = temp("truncated");
        let bytes = jpeg(None);
        let path = root.join("partial.jpg");
        std::fs::write(&path, &bytes[..bytes.len() * 6 / 10]).unwrap();
        assert!(make(&path, 256, u64::MAX).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ico_with_an_rgb_png_image() {
        let root = temp("ico");
        let mut png = Vec::new();
        let small = RgbImage::from_pixel(64, 32, Rgb([0, 200, 0]));
        PngEncoder::new(&mut png).write_image(small.as_raw(), 64, 32, image::ExtendedColorType::Rgb8).unwrap();
        let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 32, 0, 0, 1, 0, 24, 0];
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(22u32.to_le_bytes());
        ico.extend(&png);
        let path = root.join("favicon.ico");
        std::fs::write(&path, ico).unwrap();
        let preview = make(&path, 256, u64::MAX).unwrap();
        assert_eq!((preview.dimensions(), preview.get_pixel(5, 5).0), ((64, 32), [0, 200, 0, 255]));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn deep_images_reduce_like_their_8_bit_version() {
        let wide = |x: u32, y: u32| [(x * 7 % 256) as u16, (y * 3 % 256) as u16, ((x + y) % 256) as u16];
        let deep = image::ImageBuffer::from_fn(1500, 900, |x, y| image::Rgb(wide(x, y).map(|v| v * 257)));
        let flat = RgbImage::from_fn(1500, 900, |x, y| Rgb(wide(x, y).map(|v| v as u8)));
        let a = shrink(DynamicImage::ImageRgb16(deep), 256).into_rgba8();
        let b = shrink(DynamicImage::ImageRgb8(flat), 256).into_rgba8();
        assert_eq!(a.dimensions(), b.dimensions());
        assert!(a.pixels().zip(b.pixels()).all(|(p, q)| p.0.iter().zip(q.0).all(|(&u, v)| u.abs_diff(v) <= 1)));
    }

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
