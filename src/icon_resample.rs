//! Icon resampling for the dock's masters (src/dock_icons.rs), copied from
//! surfboard-rs `crates/icons/src/master.rs` and `raster.rs` (that repo's
//! port of the WebKit frontend's `areaResample`): gdk-pixbuf shrank every
//! raster with pixops' box filter, an area average like this one, so the
//! GTK-free host keeps rasters' masters as the GTK host made them
//! (docs/gtk-free-host.md has the measured differences).

/// Straight alpha from premultiplied RGBA8 (tiny-skia's output), rounded.
pub(crate) fn unpremultiply(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u32;
        match a {
            255 => {}
            0 => px[..3].fill(0),
            _ => {
                for c in &mut px[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }
}

/// `areaResample` of `icon-raster.js` (footprint 1), straight RGBA8 in and
/// out: every output pixel is the alpha-weighted mean of the source area it
/// covers, with fractional coverage at the edges, rows then columns, in
/// premultiplied floats, un-premultiplied at the end and stored as a
/// `Uint8ClampedArray` stores (rounded, ties to even). JS numbers are f64;
/// the intermediate is a `Float32Array`, f32 here too.
pub(crate) fn area_resample(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let (sw, sh, dw, dh) = (sw as usize, sh as usize, dw as usize, dh as usize);
    let cols = axis_weights(sw, dw);
    let rows = axis_weights(sh, dh);
    let mut mid = vec![0f32; sh * dw * 4];
    for y in 0..sh {
        for (x, (first, weights)) in cols.iter().enumerate() {
            let (mut r, mut g, mut b, mut a, mut total) = (0f64, 0f64, 0f64, 0f64, 0f64);
            for (k, &w) in weights.iter().enumerate() {
                let i = (y * sw + first + k) * 4;
                let alpha = src[i + 3] as f64 / 255.0;
                r += src[i] as f64 * alpha * w;
                g += src[i + 1] as f64 * alpha * w;
                b += src[i + 2] as f64 * alpha * w;
                a += src[i + 3] as f64 * w;
                total += w;
            }
            let o = (y * dw + x) * 4;
            mid[o] = (r / total) as f32;
            mid[o + 1] = (g / total) as f32;
            mid[o + 2] = (b / total) as f32;
            mid[o + 3] = (a / total) as f32;
        }
    }
    let mut out = vec![0u8; dw * dh * 4];
    for (y, (first, weights)) in rows.iter().enumerate() {
        for x in 0..dw {
            let (mut r, mut g, mut b, mut a, mut total) = (0f64, 0f64, 0f64, 0f64, 0f64);
            for (k, &w) in weights.iter().enumerate() {
                let i = ((first + k) * dw + x) * 4;
                r += mid[i] as f64 * w;
                g += mid[i + 1] as f64 * w;
                b += mid[i + 2] as f64 * w;
                a += mid[i + 3] as f64 * w;
                total += w;
            }
            let alpha = a / total;
            let k = if alpha > 0.0 { 255.0 / alpha } else { 0.0 };
            let o = (y * dw + x) * 4;
            out[o] = clamp_u8(r / total * k);
            out[o + 1] = clamp_u8(g / total * k);
            out[o + 2] = clamp_u8(b / total * k);
            out[o + 3] = clamp_u8(alpha);
        }
    }
    out
}

/// `axisWeights` of `icon-raster.js` with footprint 1: per output pixel the
/// first source pixel and the coverage of each one after it.
fn axis_weights(from: usize, to: usize) -> Vec<(usize, Vec<f64>)> {
    let scale = from as f64 / to as f64;
    (0..to)
        .map(|i| {
            let centre = (i as f64 + 0.5) * scale;
            let start = (centre - scale / 2.0).max(0.0);
            let end = (centre + scale / 2.0).min(from as f64);
            let first = start.floor() as usize;
            let last = (from - 1).min((end.ceil() as usize).saturating_sub(1));
            let weights = (first..=last)
                .map(|s| end.min(s as f64 + 1.0) - start.max(s as f64))
                .filter(|&cover| cover > 0.0)
                .collect();
            (first, weights)
        })
        .collect()
}

/// ECMAScript `ToUint8Clamp`: round to nearest, ties to even, clamped.
fn clamp_u8(value: f64) -> u8 {
    if value.is_nan() || value <= 0.0 {
        return 0;
    }
    if value >= 255.0 {
        return 255;
    }
    let floor = value.floor();
    let rounded = if value - floor > 0.5 || (value - floor == 0.5 && floor % 2.0 != 0.0) {
        floor + 1.0
    } else {
        floor
    };
    rounded as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_weights_transparent_pixels_by_alpha() {
        // Half opaque blue, half transparent "red": blue at half alpha.
        let src: Vec<u8> = (0..4).flat_map(|i| if i % 2 == 0 { [0, 0, 255, 255] } else { [255, 0, 0, 0] }).collect();
        assert_eq!(area_resample(&src, 2, 2, 1, 1), vec![0, 0, 255, 128]);
        assert_eq!(clamp_u8(127.5), 128);
        assert_eq!(clamp_u8(128.5), 128);
        assert_eq!(clamp_u8(-3.0), 0);
        let mut px = vec![64, 32, 0, 128, 9, 9, 9, 0];
        unpremultiply(&mut px);
        assert_eq!(px, vec![128, 64, 0, 128, 0, 0, 0, 0]);
    }
}
