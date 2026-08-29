//! Tooltip-only Liquid Glass paint.
//!
//! The dock plate exposes the same tuning vocabulary, but the tooltip owns a
//! separate instance and separate defaults. Keeping the painter local also
//! lets the small pointed surface evolve without coupling its treatment to the
//! much larger plate.

#[derive(Clone, Copy, Debug)]
pub struct GlassPaint {
    pub deep_depth: f64,
    pub deep_light: f64,
    pub rim_depth: f64,
    pub rim_light: f64,
    pub outer_width: f64,
    pub outer_opacity: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct GlassGeometry {
    pub body_bottom: f64,
    pub arrow_center_x: f64,
    pub arrow_gap_half: f64,
    pub arrow_shoulder: f64,
    pub arrow_height: f64,
}

impl Default for GlassPaint {
    fn default() -> Self {
        Self {
            // A tooltip is much shallower than the plate. Shorter, quieter
            // bands keep the reference's compact charcoal-glass appearance.
            deep_depth: 12.0,
            deep_light: 0.055,
            rim_depth: 1.8,
            rim_light: 0.28,
            outer_width: 1.0,
            outer_opacity: 0.5,
        }
    }
}

impl GlassPaint {
    pub fn normalized(mut self) -> Self {
        self.deep_depth = finite_clamped(self.deep_depth, 12.0, 0.0, 64.0);
        self.deep_light = finite_clamped(self.deep_light, 0.055, 0.0, 1.0);
        self.rim_depth = finite_clamped(self.rim_depth, 1.8, 0.0, 12.0);
        self.rim_light = finite_clamped(self.rim_light, 0.28, 0.0, 1.0);
        self.outer_width = finite_clamped(self.outer_width, 1.0, 0.25, 3.0);
        self.outer_opacity = finite_clamped(self.outer_opacity, 0.5, 0.0, 1.0);
        self
    }
}

fn finite_clamped(value: f64, fallback: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// Draw the compact tooltip glass treatment over an already-filled path.
/// `append_path` appends the complete squircle-body + pointer at an inset;
/// `append_body_path` appends the closed body without the pointer gap.
pub fn draw_glass_outline(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    body_radius: f64,
    geometry: GlassGeometry,
    paint: &GlassPaint,
    append_path: &dyn Fn(&gtk4::cairo::Context, f64),
    append_body_path: &dyn Fn(&gtk4::cairo::Context, f64),
) {
    let inner_edge = glass_inner_effect_edge(paint.outer_width);
    paint_plus_lighter_pairs(
        cr,
        width,
        height,
        body_radius,
        geometry,
        inner_edge,
        &[
            (paint.deep_depth, paint.deep_light),
            (paint.rim_depth, paint.rim_light),
        ],
        append_path,
        append_body_path,
    );

    // Replace the outer band instead of blending it with the tint and light
    // map. This gives the reference's clean, dark glass boundary.
    let _ = cr.save();
    cr.set_operator(gtk4::cairo::Operator::Source);
    append_path(cr, paint.outer_width);
    cr.set_source_rgba(0.0, 0.0, 0.0, paint.outer_opacity);
    cr.set_line_width(paint.outer_width);
    let _ = cr.stroke();
    let _ = cr.restore();
}

fn paint_plus_lighter_pairs(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    body_radius: f64,
    geometry: GlassGeometry,
    inner_edge: f64,
    pairs: &[(f64, f64)],
    append_path: &dyn Fn(&gtk4::cairo::Context, f64),
    append_body_path: &dyn Fn(&gtk4::cairo::Context, f64),
) {
    let w = width.ceil() as i32;
    let h = height.ceil() as i32;
    if w <= 0 || h <= 0 {
        return;
    }
    let Ok(light) = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h) else {
        return;
    };
    {
        let Ok(lcr) = gtk4::cairo::Context::new(&light) else {
            return;
        };
        for &(depth, amount) in pairs {
            if depth <= 0.0 || amount <= 0.0 {
                continue;
            }
            let steps = depth.ceil().max(1.0) as usize;
            let step = depth / steps as f64;

            // Treat the body as its own closed squircle so its lower contour
            // receives exactly the same light as the upper contour. The
            // pointer opening is then cut out explicitly rather than allowing
            // the arrow path to consume the whole lower highlight.
            let _ = lcr.save();
            let _ = lcr.push_group();
            for i in 0..steps {
                let inset = inner_edge + i as f64 * step;
                let alpha = amount * (1.0 - i as f64 / steps as f64);
                append_body_path(&lcr, inset);
                lcr.set_source_rgba(1.0, 1.0, 1.0, alpha);
                lcr.set_line_width(step + 0.5);
                let _ = lcr.stroke();
            }

            let body_height = geometry.body_bottom.max(1.0);
            let fade =
                ((inner_edge + body_radius * 0.5 + depth) / body_height).clamp(0.0, 0.5);
            let mask =
                gtk4::cairo::LinearGradient::new(0.0, 0.0, 0.0, geometry.body_bottom);
            mask.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 1.0);
            mask.add_color_stop_rgba(fade, 1.0, 1.0, 1.0, 0.0);
            mask.add_color_stop_rgba(1.0 - fade, 1.0, 1.0, 1.0, 0.0);
            mask.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 1.0);
            lcr.set_operator(gtk4::cairo::Operator::DestIn);
            let _ = lcr.set_source(&mask);
            let _ = lcr.paint();

            if geometry.arrow_height > f64::EPSILON && geometry.arrow_gap_half > 0.0 {
                let band_top = geometry.body_bottom - inner_edge - depth - 1.0;
                let band_bottom = geometry.body_bottom + 1.0;
                let gap = geometry.arrow_gap_half + 0.5;
                lcr.set_operator(gtk4::cairo::Operator::Clear);
                lcr.rectangle(
                    geometry.arrow_center_x - gap,
                    band_top,
                    gap * 2.0,
                    band_bottom - band_top + geometry.arrow_height,
                );
                let _ = lcr.fill();
            }
            let _ = lcr.pop_group_to_source();
            lcr.set_operator(gtk4::cairo::Operator::Add);
            let _ = lcr.paint();
            let _ = lcr.restore();

            if geometry.arrow_height <= f64::EPSILON {
                continue;
            }

            // Continue the lower body highlight around the real shoulder path
            // and a short way down each flank. This replaces the detached hard
            // cutoff with one continuous contour, while a vertical fade keeps
            // the middle of the arrow from becoming a fully illuminated rim.
            let _ = lcr.save();
            // The integrated path also contains the horizontal body rim just
            // outside each shoulder. Keep this pass inside the opening so Add
            // cannot double-light those short rim segments.
            let shoulder_clip_half = geometry.arrow_gap_half + 0.75;
            lcr.rectangle(
                geometry.arrow_center_x - shoulder_clip_half,
                geometry.body_bottom - inner_edge - depth - 1.0,
                shoulder_clip_half * 2.0,
                inner_edge + depth + geometry.arrow_height + 2.0,
            );
            lcr.clip();
            let _ = lcr.push_group();
            for i in 0..steps {
                let inset = inner_edge + i as f64 * step;
                let alpha = amount * 0.9 * (1.0 - i as f64 / steps as f64);
                append_path(&lcr, inset);
                lcr.set_source_rgba(1.0, 1.0, 1.0, alpha);
                lcr.set_line_width(step + 0.5);
                let _ = lcr.stroke();
            }
            let shoulder_start = geometry.body_bottom - inner_edge - depth - 1.0;
            let max_reach = (geometry.arrow_height * 0.58).max(1.0);
            let shoulder_reach = (geometry.arrow_shoulder * 0.55 + 1.5)
                .min(max_reach)
                .max(1.0);
            let shoulder_end = geometry.body_bottom + shoulder_reach;
            let baseline_stop = ((geometry.body_bottom - shoulder_start)
                / (shoulder_end - shoulder_start))
                .clamp(0.0, 1.0);
            let shoulder_mask = gtk4::cairo::LinearGradient::new(
                0.0,
                shoulder_start,
                0.0,
                shoulder_end,
            );
            shoulder_mask.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.0);
            shoulder_mask.add_color_stop_rgba(baseline_stop, 1.0, 1.0, 1.0, 1.0);
            shoulder_mask.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
            lcr.set_operator(gtk4::cairo::Operator::DestIn);
            let _ = lcr.set_source(&shoulder_mask);
            let _ = lcr.paint();
            let _ = lcr.pop_group_to_source();
            lcr.set_operator(gtk4::cairo::Operator::Add);
            let _ = lcr.paint();
            let _ = lcr.restore();

            // A separate, restrained pass lights only the tip and the last
            // short section of its flanks. The shoulder/opening stays dark.
            let _ = lcr.save();
            let _ = lcr.push_group();
            for i in 0..steps {
                let inset = inner_edge + i as f64 * step;
                let alpha = (amount * 1.6).min(1.0) * (1.0 - i as f64 / steps as f64);
                append_path(&lcr, inset);
                lcr.set_source_rgba(1.0, 1.0, 1.0, alpha);
                lcr.set_line_width(step + 0.5);
                let _ = lcr.stroke();
            }
            let tip_y = geometry.body_bottom + geometry.arrow_height;
            let tip_reach = (inner_edge + depth * 0.6 + 1.5)
                .min(geometry.arrow_height)
                .max(1.0);
            let tip_mask = gtk4::cairo::LinearGradient::new(
                0.0,
                tip_y - tip_reach,
                0.0,
                tip_y,
            );
            tip_mask.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.0);
            // Bring the light in earlier along both sides of the rounded
            // fillet. Keeping the reach fixed prevents a full-edge rim, while
            // the gentler ramp reads as a tiny V/U contour instead of an
            // isolated bright cap at the horizontal apex.
            tip_mask.add_color_stop_rgba(0.18, 1.0, 1.0, 1.0, 0.18);
            tip_mask.add_color_stop_rgba(0.55, 1.0, 1.0, 1.0, 0.62);
            tip_mask.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 1.0);
            lcr.set_operator(gtk4::cairo::Operator::DestIn);
            let _ = lcr.set_source(&tip_mask);
            let _ = lcr.paint();
            let _ = lcr.pop_group_to_source();
            lcr.set_operator(gtk4::cairo::Operator::Add);
            let _ = lcr.paint();
            let _ = lcr.restore();
        }
    }

    let mut light = light;
    if let Ok(mut data) = light.data() {
        for pixel in data.chunks_exact_mut(4) {
            // Preserve fill alpha while adding light to its premultiplied RGB.
            let value = u32::from_ne_bytes([pixel[0], pixel[1], pixel[2], pixel[3]])
                & 0x00FF_FFFF;
            pixel.copy_from_slice(&value.to_ne_bytes());
        }
    }

    let _ = cr.save();
    append_path(cr, inner_edge);
    cr.clip();
    cr.set_operator(gtk4::cairo::Operator::Add);
    let _ = cr.set_source_surface(&light, 0.0, 0.0);
    let _ = cr.paint();
    let _ = cr.restore();
}

fn glass_inner_effect_edge(outer_width: f64) -> f64 {
    (outer_width + outer_width / 2.0).max(0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_values_are_bounded_independently() {
        let paint = GlassPaint {
            deep_depth: f64::NAN,
            deep_light: 3.0,
            rim_depth: -1.0,
            rim_light: f64::INFINITY,
            outer_width: 9.0,
            outer_opacity: -2.0,
        }
        .normalized();

        assert_eq!(paint.deep_depth, 12.0);
        assert_eq!(paint.deep_light, 1.0);
        assert_eq!(paint.rim_depth, 0.0);
        assert_eq!(paint.rim_light, 0.28);
        assert_eq!(paint.outer_width, 3.0);
        assert_eq!(paint.outer_opacity, 0.0);
    }
}
