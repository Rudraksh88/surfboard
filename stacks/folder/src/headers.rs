//! What an image's container says before its pixels are decoded: a JPEG's
//! orientation from its segments, an AVIF's size and orientation from its
//! primary item, an ICO's best image. Enough to bound the working set and
//! orient the preview without a decode or a second copy of the file.

use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;

use image::metadata::Orientation;

/// Metadata larger than this is not read (an AVIF's `meta` box is a few KB).
const MAX_META: u64 = 1 << 20;

fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn le16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn le32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// A JPEG's orientation as Pillow's `exif_transpose` reads it: the first EXIF
/// segment's Orientation tag, else `tiff:Orientation` in the (last) XMP packet.
pub fn jpeg_orientation(bytes: &[u8]) -> Orientation {
    let (mut exif, mut xmp) = (None, None);
    for (marker, data) in jpeg_segments(bytes) {
        if marker != 0xE1 {
            continue;
        }
        if let Some(tiff) = data.strip_prefix(b"Exif\0\0") {
            exif.get_or_insert(tiff);
        } else if let Some(packet) = data.strip_prefix(b"http://ns.adobe.com/xap/1.0/\0") {
            xmp = Some(packet);
        }
    }
    exif.and_then(Orientation::from_exif_chunk)
        .or_else(|| xmp.and_then(xmp_orientation))
        .unwrap_or(Orientation::NoTransforms)
}

/// The segments before the image data: marker and payload.
fn jpeg_segments(bytes: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut at = 2; // after SOI
    std::iter::from_fn(move || loop {
        // A marker may be preceded by 0xFF fill bytes.
        while bytes.get(at) == Some(&0xFF) && bytes.get(at + 1) == Some(&0xFF) {
            at += 1;
        }
        if bytes.get(at) != Some(&0xFF) {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        at += 2;
        match marker {
            0x01 | 0xD0..=0xD8 => continue, // no length
            0xD9 | 0xDA => return None,     // EOI, SOS: the headers are over
            _ => {}
        }
        let length = be16(bytes, at)? as usize;
        let data = bytes.get(at + 2..at + length)?;
        at += length;
        return Some((marker, data));
    })
}

/// Pillow's `tiff:Orientation(="|>)([0-9])`: the first digit so written.
fn xmp_orientation(packet: &[u8]) -> Option<Orientation> {
    const TAG: &[u8] = b"tiff:Orientation";
    let mut rest = packet;
    while let Some(at) = rest.windows(TAG.len()).position(|w| w == TAG) {
        rest = &rest[at + TAG.len()..];
        let value = rest.strip_prefix(b"=\"").or_else(|| rest.strip_prefix(b">"));
        if let Some(&digit) = value.and_then(|v| v.first()).filter(|d| d.is_ascii_digit()) {
            return Some(Orientation::from_exif(digit - b'0').unwrap_or(Orientation::NoTransforms));
        }
    }
    None
}

/// An AVIF's primary image as its boxes describe it.
#[derive(Debug, PartialEq)]
pub struct Avif {
    /// Its `ispe` size; None when the file names none.
    pub size: Option<(u32, u32)>,
    /// Its `irot`/`imir` as an EXIF orientation. Pillow takes the orientation
    /// from these alone, over any EXIF Orientation tag.
    pub orientation: Orientation,
}

/// The primary image of an AVIF (an `avif` brand in `ftyp`), read from its
/// `meta` box; the coded data is skipped. None for any other file.
pub fn avif<R: Read + Seek>(reader: &mut R) -> Option<Avif> {
    let (kind, body) = next_box(reader)?;
    if &kind != b"ftyp" || body > 4096 {
        return None;
    }
    let ftyp = read_body(reader, body)?;
    let brands = std::iter::once(ftyp.get(..4)?).chain(ftyp.get(8..)?.chunks_exact(4));
    if !brands.into_iter().any(|brand| brand == b"avif") {
        return None;
    }
    let unknown = Avif { size: None, orientation: Orientation::NoTransforms };
    for _ in 0..64 {
        let Some((kind, body)) = next_box(reader) else { break };
        if &kind == b"meta" {
            let meta = (body <= MAX_META).then(|| read_body(reader, body)).flatten();
            return Some(meta.map_or(unknown, |meta| primary(&meta)));
        }
        let Ok(skip) = i64::try_from(body) else { break };
        if reader.seek(SeekFrom::Current(skip)).is_err() {
            break;
        }
    }
    Some(unknown)
}

/// A box header from a stream: its type and the length of its body.
fn next_box<R: Read>(reader: &mut R) -> Option<([u8; 4], u64)> {
    let mut header = [0u8; 8];
    reader.read_exact(&mut header).ok()?;
    let kind = header[4..8].try_into().ok()?;
    match be32(&header, 0)? {
        1 => {
            let mut large = [0u8; 8];
            reader.read_exact(&mut large).ok()?;
            u64::from_be_bytes(large).checked_sub(16).map(|body| (kind, body))
        }
        // 0 (to the end of the file) is only allowed for the coded data.
        size => u64::from(size).checked_sub(8).map(|body| (kind, body)),
    }
}

fn read_body<R: Read>(reader: &mut R, length: u64) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    reader.take(length).read_to_end(&mut body).ok()?;
    (body.len() as u64 == length).then_some(body)
}

/// The boxes in `data`: type and body.
fn boxes(mut data: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        let kind: [u8; 4] = data.get(4..8)?.try_into().ok()?;
        let (header, size) = match be32(data, 0)? {
            0 => (8, data.len()),
            1 => (16, usize::try_from(u64::from_be_bytes(data.get(8..16)?.try_into().ok()?)).ok()?),
            size => (8, size as usize),
        };
        let body = data.get(header..size)?;
        data = &data[size..];
        Some((kind, body))
    })
}

/// The primary item's size and orientation from a `meta` body: `pitm` names
/// it, `ipma` lists its properties by index into `ipco`.
fn primary(meta: &[u8]) -> Avif {
    let (mut item, mut properties, mut associations) = (None, Vec::new(), Vec::new());
    for (kind, body) in boxes(meta.get(4..).unwrap_or_default()) {
        match &kind {
            b"pitm" => item = if body.first() == Some(&0) { be16(body, 4).map(u32::from) } else { be32(body, 4) },
            b"iprp" => {
                for (kind, body) in boxes(body) {
                    match &kind {
                        b"ipco" => properties = boxes(body).collect(),
                        b"ipma" => associations = ipma(body),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let own: Vec<&([u8; 4], &[u8])> = match associations.iter().find(|(id, _)| Some(*id) == item) {
        Some((_, indices)) => indices.iter().filter_map(|&i| properties.get(i.checked_sub(1)?)).collect(),
        None => Vec::new(),
    };
    let ispe = |(_, body): &&([u8; 4], &[u8])| Some((be32(body, 4)?, be32(body, 8)?));
    let size = match own.iter().find(|(kind, _)| kind == b"ispe") {
        Some(property) => ispe(property),
        // No primary to go by: the largest size any image declares.
        None => properties.iter().filter(|(kind, _)| kind == b"ispe").filter_map(|p| ispe(&p))
            .max_by_key(|&(w, h)| u64::from(w) * u64::from(h)),
    };
    let angle = own.iter().find(|(kind, _)| kind == b"irot").and_then(|(_, body)| body.first()).map_or(0, |b| b & 3);
    let axis = own.iter().find(|(kind, _)| kind == b"imir").and_then(|(_, body)| body.first()).map(|b| b & 1);
    Avif { size, orientation: rotation(angle, axis) }
}

/// `ipma` entries: item ID and its property indices (1-based).
fn ipma(body: &[u8]) -> Vec<(u32, Vec<usize>)> {
    let (Some(&version), Some(flags), Some(count)) = (body.first(), be32(body, 0), be32(body, 4)) else {
        return Vec::new();
    };
    let wide = flags & 1 != 0;
    let mut at = 8;
    let mut entries = Vec::new();
    for _ in 0..count.min(4096) {
        let id = if version < 1 { be16(body, at).map(u32::from) } else { be32(body, at) };
        let Some(id) = id else { break };
        at += if version < 1 { 2 } else { 4 };
        let Some(&n) = body.get(at) else { break };
        at += 1;
        let mut indices = Vec::new();
        for _ in 0..n {
            let index = if wide { be16(body, at).map(|v| v & 0x7FFF) } else { body.get(at).map(|&v| u16::from(v & 0x7F)) };
            let Some(index) = index else { break };
            at += if wide { 2 } else { 1 };
            indices.push(usize::from(index));
        }
        entries.push((id, indices));
    }
    entries
}

/// `irot` (anticlockwise quarter turns) then `imir` (0: top and bottom
/// exchanged, 1: left and right), as the EXIF orientation Pillow derives.
fn rotation(angle: u8, axis: Option<u8>) -> Orientation {
    let exif = match (angle, axis) {
        (0, None) => 1,
        (0, Some(1)) | (2, Some(0)) => 2,
        (2, None) => 3,
        (0, Some(_)) | (2, Some(_)) => 4,
        (1, Some(0)) | (3, Some(1)) => 5,
        (3, None) => 6,
        (1, Some(_)) | (3, Some(_)) => 7,
        (1, None) => 8,
        _ => 1,
    };
    Orientation::from_exif(exif).unwrap_or(Orientation::NoTransforms)
}

/// Where an ICO's largest image (then deepest, as Pillow picks) is stored,
/// when that image is a PNG. None for BMP images and damaged directories.
pub fn ico_png(bytes: &[u8]) -> Option<Range<usize>> {
    if le16(bytes, 0)? != 0 || le16(bytes, 2)? != 1 {
        return None;
    }
    let side = |b: u8| if b == 0 { 256 } else { u32::from(b) };
    let best = (0..usize::from(le16(bytes, 4)?))
        .filter_map(|i| {
            let entry = bytes.get(6 + 16 * i..6 + 16 * (i + 1))?;
            let area = side(entry[0]) * side(entry[1]);
            Some(((area, le16(entry, 6)?), (le32(entry, 12)? as usize, le32(entry, 8)? as usize)))
        })
        .max_by_key(|(score, _)| *score)?;
    let (offset, length) = best.1;
    let range = offset..offset.checked_add(length)?;
    bytes.get(range.clone())?.starts_with(b"\x89PNG\r\n\x1a\n").then_some(range)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Cursor;

    fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        [&(body.len() as u32 + 8).to_be_bytes()[..], kind, body].concat()
    }

    fn full(kind: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
        let head = (u32::from(version) << 24 | flags).to_be_bytes();
        boxed(kind, &[&head[..], body].concat())
    }

    /// An AVIF skeleton: a thumbnail (item 2) and the primary (item 1) with
    /// the given transforms; its coded data is a large `mdat` before `meta`.
    fn avif_file(brands: &[u8], transforms: &[Vec<u8>]) -> Vec<u8> {
        let ftyp = boxed(b"ftyp", &[&brands[..4], &[0, 0, 0, 0], &brands[4..]].concat());
        let mut ipco = vec![
            full(b"ispe", 0, 0, &[&320u32.to_be_bytes()[..], &240u32.to_be_bytes()].concat()),
            full(b"ispe", 0, 0, &[&8000u32.to_be_bytes()[..], &6000u32.to_be_bytes()].concat()),
        ];
        ipco.extend(transforms.iter().cloned());
        let primary: Vec<u8> = std::iter::once(2u8).chain(3..3 + transforms.len() as u8).collect();
        let ipma = full(b"ipma", 0, 0, &[
            &2u32.to_be_bytes()[..],
            &2u16.to_be_bytes(), &[1, 0x81],
            &1u16.to_be_bytes(), &[primary.len() as u8], &primary,
        ].concat());
        let meta = full(b"meta", 0, 0, &[
            full(b"hdlr", 0, 0, b"\0\0\0\0pict"),
            full(b"pitm", 0, 0, &1u16.to_be_bytes()),
            boxed(b"iprp", &[boxed(b"ipco", &ipco.concat()), ipma].concat()),
        ].concat());
        [ftyp, boxed(b"mdat", &vec![7u8; 100_000]), meta].concat()
    }

    #[test]
    fn avif_primary_size_and_orientation_as_pillow_reads_them() {
        let irot = |a: u8| boxed(b"irot", &[a]);
        let imir = |a: u8| boxed(b"imir", &[a]);
        // Pillow 12.2 writes EXIF orientations 1-8 as these transforms and
        // reads them back as the same orientation.
        let cases = [
            (vec![], 1), (vec![imir(1)], 2), (vec![irot(2)], 3), (vec![imir(0)], 4),
            (vec![irot(1), imir(0)], 5), (vec![irot(3)], 6), (vec![irot(3), imir(0)], 7), (vec![irot(1)], 8),
        ];
        for (transforms, exif) in cases {
            let parsed = avif(&mut Cursor::new(avif_file(b"avifmif1miaf", &transforms))).unwrap();
            assert_eq!(parsed.size, Some((8000, 6000)), "the primary, not the thumbnail");
            assert_eq!(parsed.orientation, Orientation::from_exif(exif).unwrap(), "EXIF {exif}");
        }
        // Compatible brand only, and files that are no AVIF.
        assert!(avif(&mut Cursor::new(avif_file(b"mif1avif", &[]))).is_some());
        assert_eq!(avif(&mut Cursor::new(avif_file(b"heicmif1", &[]))), None);
        assert_eq!(avif(&mut Cursor::new(b"\x89PNG\r\n\x1a\n")), None);
        let mut truncated = avif_file(b"avif", &[]);
        truncated.truncate(200);
        assert_eq!(avif(&mut Cursor::new(truncated)), Some(Avif { size: None, orientation: Orientation::NoTransforms }));
    }

    fn jpeg(segments: &[(u8, Vec<u8>)]) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8];
        for (marker, data) in segments {
            bytes.extend([0xFF, *marker]);
            bytes.extend((data.len() as u16 + 2).to_be_bytes());
            bytes.extend(data);
        }
        bytes.extend([0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
        bytes
    }

    /// An APP1 EXIF payload with only an Orientation tag.
    pub(crate) fn exif(orientation: u16) -> Vec<u8> {
        let mut tiff = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01".to_vec();
        tiff.extend([0x01, 0x12, 0, 3, 0, 0, 0, 1]);
        tiff.extend(orientation.to_be_bytes());
        tiff.extend([0, 0, 0, 0, 0, 0]);
        tiff
    }

    /// An APP1 XMP payload.
    pub(crate) fn xmp(text: &str) -> Vec<u8> {
        [&b"http://ns.adobe.com/xap/1.0/\0"[..], text.as_bytes()].concat()
    }

    #[test]
    fn jpeg_orientation_from_exif_then_xmp() {
        let jfif = (0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0".to_vec());
        assert_eq!(jpeg_orientation(&jpeg(&[jfif.clone(), (0xE1, exif(6))])), Orientation::Rotate90);
        assert_eq!(jpeg_orientation(&jpeg(&[(0xE1, xmp("<x tiff:Orientation=\"8\"/>"))])), Orientation::Rotate270);
        assert_eq!(jpeg_orientation(&jpeg(&[(0xE1, xmp("<tiff:Orientation>3</tiff:Orientation>"))])), Orientation::Rotate180);
        // EXIF wins over XMP; no orientation at all is none.
        assert_eq!(jpeg_orientation(&jpeg(&[(0xE1, exif(3)), (0xE1, xmp("tiff:Orientation=\"8\""))])), Orientation::Rotate180);
        assert_eq!(jpeg_orientation(&jpeg(&[jfif])), Orientation::NoTransforms);
        // Segments after the image data, and damaged lengths, are not read.
        let mut late = jpeg(&[]);
        late.extend([0xFF, 0xE1, 0, 30]);
        late.extend(&exif(6)[..28]);
        assert_eq!(jpeg_orientation(&late), Orientation::NoTransforms);
        assert_eq!(jpeg_orientation(&[0xFF, 0xD8, 0xFF, 0xE1, 0, 1]), Orientation::NoTransforms);
    }

    #[test]
    fn ico_largest_png_image() {
        let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
        let mut ico = vec![0, 0, 1, 0, 3, 0];
        let entries = [(16u8, 32u16, 60u32, 4u32), (0, 32, 64, png.len() as u32), (48, 32, 90, 4)];
        for (side, bpp, offset, length) in entries {
            ico.extend([side, side, 0, 0, 1, 0]);
            ico.extend(bpp.to_le_bytes());
            ico.extend(length.to_le_bytes());
            ico.extend(offset.to_le_bytes());
        }
        ico.resize(64, 0);
        ico.extend(&png);
        assert_eq!(ico_png(&ico), Some(64..64 + png.len()));
        ico[64] = b'B'; // the largest is a BMP
        assert_eq!(ico_png(&ico), None);
        assert_eq!(ico_png(&ico[..20]), None);
    }
}
