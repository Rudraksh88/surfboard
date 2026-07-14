//! Canonical geometry for the Settings content/blur surface.
//!
//! Keep native allocation, direct Wayland regions, Better Blur override, and
//! the Settings page's CSS clip sourced from these values.

pub const WIDTH: i32 = 900;
pub const HEIGHT: i32 = 650;
pub const RADIUS: f64 = 20.0;
pub const CIRCLE_K: f64 = 0.552_284_749_8;
