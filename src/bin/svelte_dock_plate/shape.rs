use gtk4::cairo;

use super::wayland_mask::SpanRect;

pub const DEFAULT_RADIUS: f64 = 28.0;
pub const DEFAULT_K: f64 = 0.8;
const CORNER_STEPS: usize = 12;

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub radius: f64,
    pub k: f64,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            radius: DEFAULT_RADIUS,
            k: DEFAULT_K,
        }
    }
}

impl Shape {
    pub fn normalized(mut self) -> Self {
        self.radius = finite_or(self.radius, DEFAULT_RADIUS).clamp(1.0, 64.0);
        self.k = finite_or(self.k, DEFAULT_K).clamp(0.552_284_749_8, 0.95);
        self
    }
}

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

pub fn append_path(cr: &cairo::Context, width: f64, height: f64, inset: f64, shape: &Shape) {
    let left = inset;
    let top = inset;
    let right = (width - inset).max(left);
    let bottom = (height - inset).max(top);
    let radius = shape
        .radius
        .min((right - left) / 2.0)
        .min((bottom - top) / 2.0)
        .max(0.0);
    let handle = shape.k * radius;

    cr.new_sub_path();
    cr.move_to((left + right) / 2.0, top);
    cr.line_to(right - radius, top);
    cr.curve_to(
        right - radius + handle,
        top,
        right,
        top + radius - handle,
        right,
        top + radius,
    );
    cr.line_to(right, bottom - radius);
    cr.curve_to(
        right,
        bottom - radius + handle,
        right - radius + handle,
        bottom,
        right - radius,
        bottom,
    );
    cr.line_to(left + radius, bottom);
    cr.curve_to(
        left + radius - handle,
        bottom,
        left,
        bottom - radius + handle,
        left,
        bottom - radius,
    );
    cr.line_to(left, top + radius);
    cr.curve_to(
        left,
        top + radius - handle,
        left + radius - handle,
        top,
        left + radius,
        top,
    );
    cr.close_path();
}

pub fn region_spans(width: i32, height: i32, shape: &Shape) -> Vec<SpanRect> {
    if width <= 0 || height <= 0 {
        return Vec::new();
    }
    let points = sampled_outline(width as f64, height as f64, shape);
    let mut rows = Vec::with_capacity(height as usize);

    for y in 0..height {
        let scan_y = y as f64 + 0.5;
        let mut intersections = Vec::new();
        for edge in points.windows(2) {
            let (x1, y1) = edge[0];
            let (x2, y2) = edge[1];
            if (y1 > scan_y) == (y2 > scan_y) {
                continue;
            }
            let t = (scan_y - y1) / (y2 - y1);
            intersections.push(x1 + t * (x2 - x1));
        }
        intersections.sort_by(f64::total_cmp);
        let (Some(left), Some(right)) = (intersections.first(), intersections.last()) else {
            continue;
        };
        // Round conservatively (inward): these spans drive the blur region,
        // and any pixel granted past the anti-aliased shape edge shows as a
        // blur fringe peeking out from behind the outline.
        let x = left.ceil().max(0.0) as i32;
        let end = right.floor().min(width as f64) as i32;
        if end > x {
            rows.push(SpanRect {
                x,
                y,
                width: end - x,
                height: 1,
            });
        }
    }

    let mut merged: Vec<SpanRect> = Vec::new();
    for row in rows {
        if let Some(last) = merged.last_mut() {
            if last.x == row.x && last.width == row.width && last.y + last.height == row.y {
                last.height += 1;
                continue;
            }
        }
        merged.push(row);
    }
    merged
}

fn sampled_outline(width: f64, height: f64, shape: &Shape) -> Vec<(f64, f64)> {
    let radius = shape.radius.min(width / 2.0).min(height / 2.0).max(0.0);
    let handle = shape.k * radius;
    let mut points = vec![(width / 2.0, 0.0), (width - radius, 0.0)];
    append_cubic(
        &mut points,
        (width - radius, 0.0),
        (width - radius + handle, 0.0),
        (width, radius - handle),
        (width, radius),
    );
    points.push((width, height - radius));
    append_cubic(
        &mut points,
        (width, height - radius),
        (width, height - radius + handle),
        (width - radius + handle, height),
        (width - radius, height),
    );
    points.push((radius, height));
    append_cubic(
        &mut points,
        (radius, height),
        (radius - handle, height),
        (0.0, height - radius + handle),
        (0.0, height - radius),
    );
    points.push((0.0, radius));
    append_cubic(
        &mut points,
        (0.0, radius),
        (0.0, radius - handle),
        (radius - handle, 0.0),
        (radius, 0.0),
    );
    points.push((width / 2.0, 0.0));
    points
}

fn append_cubic(
    points: &mut Vec<(f64, f64)>,
    p0: (f64, f64),
    c1: (f64, f64),
    c2: (f64, f64),
    p3: (f64, f64),
) {
    for i in 1..=CORNER_STEPS {
        let t = i as f64 / CORNER_STEPS as f64;
        let u = 1.0 - t;
        let a = u * u * u;
        let b = 3.0 * u * u * t;
        let c = 3.0 * u * t * t;
        let d = t * t * t;
        points.push((
            a * p0.0 + b * c1.0 + c * c2.0 + d * p3.0,
            a * p0.1 + b * c1.1 + c * c2.1 + d * p3.1,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_covers_center_and_rejects_extreme_corners() {
        let spans = region_spans(300, 74, &Shape::default());
        assert!(spans
            .iter()
            .any(|r| r.y <= 37 && r.y + r.height > 37 && r.x == 0 && r.width == 300));
        assert!(spans.iter().all(|r| !(r.y == 0 && r.x == 0)));
        assert_eq!(spans.iter().map(|r| r.height).sum::<i32>(), 74);
    }

    #[test]
    fn tiny_shapes_remain_valid() {
        let spans = region_spans(8, 6, &Shape::default());
        assert!(!spans.is_empty());
        assert!(spans
            .iter()
            .all(|r| r.x >= 0 && r.width > 0 && r.x + r.width <= 8));
    }
}
