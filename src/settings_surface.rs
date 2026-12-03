//! Canonical geometry for the Settings content/blur surface.
//!
//! Keep native allocation, direct Wayland regions, Better Blur override, and
//! the Settings window's shape (stacks/ui/settings Style.windowRadius) sourced
//! from these values. The corners are the dock plate's squircle: its k, and
//! Better Blur's superellipse for it (docs/squircle-surfaces.md).

pub const DEFAULT_WIDTH: i32 = 900;
pub const DEFAULT_HEIGHT: i32 = 650;
pub const MIN_WIDTH: i32 = 720;
pub const MIN_HEIGHT: i32 = 520;
pub const MAX_WIDTH: i32 = 2_400;
pub const MAX_HEIGHT: i32 = 1_600;
pub const RADIUS: f64 = 22.0;
