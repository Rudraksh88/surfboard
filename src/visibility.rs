use std::collections::HashSet;

use crate::wl::{Task, WindowGeometry, STATE_KEEP_ABOVE, STATE_KEEP_BELOW};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn contains_point(self, x: f64, y: f64) -> bool {
        x >= f64::from(self.x)
            && y >= f64::from(self.y)
            && x < f64::from(self.x + self.width)
            && y < f64::from(self.y + self.height)
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        if !self.intersects(other) {
            return None;
        }
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Some(Self {
            x,
            y,
            width: (self.x + self.width).min(other.x + other.width) - x,
            height: (self.y + self.height).min(other.y + other.height) - y,
        })
    }

    pub fn expanded(self, amount: i32) -> Self {
        Self {
            x: self.x - amount,
            y: self.y - amount,
            width: self.width + amount * 2,
            height: self.height + amount * 2,
        }
    }

    pub fn intersects(self, other: Self) -> bool {
        self.width > 0
            && self.height > 0
            && other.width > 0
            && other.height > 0
            && self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }
}

impl From<WindowGeometry> for Rect {
    fn from(value: WindowGeometry) -> Self {
        Self {
            x: value.x,
            y: value.y,
            width: value.width,
            height: value.height,
        }
    }
}

/// Logical dock rectangle within a monitor. The plate dimensions are the
/// authoritative visible bounds supplied by the frontend.
pub fn dock_rect(
    monitor: Rect,
    plate_size: (i32, i32),
    floating_margin: i32,
    docked: bool,
) -> Rect {
    let (width, height) = plate_size;
    let bottom_margin = if docked { 0 } else { floating_margin.max(0) };
    Rect {
        x: monitor.x + (monitor.width - width) / 2,
        y: monitor.y + monitor.height - bottom_margin - height,
        width,
        height,
    }
}

pub fn task_is_on_current_desktop(task: &Task, current: &HashSet<String>) -> bool {
    task.desktops.is_empty()
        || current.is_empty()
        || task
            .desktops
            .iter()
            .any(|desktop| current.contains(desktop))
}

/// Windows that can cover the Top-layer icons must also block the Overlay
/// trigger. Maximization alone does not put a window above the dock.
pub fn input_occlusions(
    tasks: &[Task],
    current_desktops: &HashSet<String>,
    showing_desktop: bool,
) -> Vec<Rect> {
    if showing_desktop {
        return Vec::new();
    }
    let mut rects: Vec<Rect> = tasks
        .iter()
        .filter(|task| {
            !task.minimized
                && task.state & STATE_KEEP_BELOW == 0
                && (task.fullscreen_above_dock || task.state & STATE_KEEP_ABOVE != 0)
                && task_is_on_current_desktop(task, current_desktops)
                && task.geometry.width > 0
                && task.geometry.height > 0
        })
        .map(|task| task.geometry.into())
        .collect();
    // Snapshot order is not stacking order. Keep the cache stable when only
    // task ordering changes, avoiding needless input-region commits.
    rects.sort_unstable_by_key(|rect| (rect.x, rect.y, rect.width, rect.height));
    rects.dedup();
    rects
}

pub fn is_obstructed(
    tasks: &[Task],
    current_desktops: &HashSet<String>,
    dock: Rect,
    clearance: i32,
    showing_desktop: bool,
) -> bool {
    // Show Desktop clears the screen without touching window geometry — KWin only
    // marks the windows hidden (and windowaperture flings them to the corners), so
    // every task still reports the rect it had. Nothing can obstruct a dock while
    // it is on, and the Plasma panel slides back in for it; match that.
    if showing_desktop {
        return false;
    }
    let target = dock.expanded(clearance.max(0));
    tasks.iter().any(|task| {
        !task.minimized
            && task_is_on_current_desktop(task, current_desktops)
            && target.intersects(task.geometry.into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(rect: Rect) -> Task {
        Task {
            uuid: "window".into(),
            title: String::new(),
            app_id: "org.example.App".into(),
            pid: None,
            resource_name: String::new(),
            process: crate::process::Identity::default(),
            active: false,
            minimized: false,
            fullscreen_above_dock: false,
            state: 0,
            desktops: Vec::new(),
            activities: Vec::new(),
            geometry: WindowGeometry {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            },
        }
    }

    #[test]
    fn maximization_dodges_but_only_fullscreen_or_keep_above_blocks_input() {
        let rect = Rect { x: 0, y: 0, width: 1920, height: 1080 };
        let mut window = task(rect);
        window.state = crate::wl::STATE_MAXIMIZED;
        let desktop = HashSet::new();
        assert!(is_obstructed(&[window.clone()], &desktop, rect, 0, false));
        assert!(input_occlusions(&[window.clone()], &desktop, false).is_empty());

        for flag in [crate::wl::STATE_FULLSCREEN, STATE_KEEP_ABOVE] {
            window.state = crate::wl::STATE_MAXIMIZED | flag;
            window.fullscreen_above_dock = flag == crate::wl::STATE_FULLSCREEN;
            // An inactive Keep Above window (or fullscreen on another output)
            // can still cover the dock; focus alone isn't the criterion.
            window.active = false;
            assert_eq!(input_occlusions(&[window.clone()], &desktop, false), vec![rect]);
        }
        window.state = crate::wl::STATE_FULLSCREEN;
        window.fullscreen_above_dock = false;
        assert!(input_occlusions(&[window], &desktop, false).is_empty());
    }

    #[test]
    fn input_occlusion_respects_desktops_minimization_and_show_desktop() {
        let rect = Rect { x: 300, y: 400, width: 600, height: 500 };
        let mut window = task(rect);
        window.state = STATE_KEEP_ABOVE;
        let desktop = HashSet::from(["current".into()]);
        assert_eq!(input_occlusions(&[window.clone()], &desktop, false), vec![rect]);
        assert!(input_occlusions(&[window.clone()], &desktop, true).is_empty());
        window.minimized = true;
        assert!(input_occlusions(&[window.clone()], &desktop, false).is_empty());
        window.minimized = false;
        window.desktops = vec!["elsewhere".into()];
        assert!(input_occlusions(&[window.clone()], &desktop, false).is_empty());
        window.desktops = vec!["current".into()];
        assert_eq!(input_occlusions(&[window.clone()], &desktop, false), vec![rect]);
        window.geometry.width = 0;
        assert!(input_occlusions(&[window], &desktop, false).is_empty());
    }

    #[test]
    fn occlusion_clips_only_the_covered_part_of_an_offset_output() {
        let monitor = Rect { x: 1920, y: -100, width: 1280, height: 720 };
        let strip = dock_rect(monitor, (640, 24), 0, true);
        let covered = Rect { x: 2400, y: 0, width: 200, height: 700 };
        let overlap = strip.intersection(covered).unwrap();
        assert_eq!(overlap, Rect { x: 2400, y: 596, width: 200, height: 24 });
        assert_eq!((overlap.x - strip.x, overlap.y - strip.y), (160, 0));
        assert!(!covered.contains_point(2399.5, 619.5));
        assert!(covered.contains_point(2400.0, 619.5));
        assert!(!covered.contains_point(2600.0, 619.5));
        assert!(strip.intersection(Rect { x: 0, y: 0, width: 1920, height: 1080 }).is_none());
    }

    #[test]
    fn dock_geometry_respects_monitor_origin_and_float_margin() {
        let monitor = Rect {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
        };
        assert_eq!(
            dock_rect(monitor, (600, 80), 12, false),
            Rect {
                x: 2900,
                y: 1348,
                width: 600,
                height: 80,
            }
        );
        assert_eq!(dock_rect(monitor, (600, 80), 12, true).y, 1360);
    }

    #[test]
    fn dodge_ignores_minimized_and_other_desktop_windows() {
        let dock = Rect {
            x: 400,
            y: 900,
            width: 600,
            height: 80,
        };
        let mut overlapping = task(Rect {
            x: 500,
            y: 850,
            width: 300,
            height: 100,
        });
        assert!(is_obstructed(
            &[overlapping.clone()],
            &HashSet::new(),
            dock,
            0,
            false,
        ));

        overlapping.minimized = true;
        assert!(!is_obstructed(
            &[overlapping.clone()],
            &HashSet::new(),
            dock,
            0,
            false,
        ));

        overlapping.minimized = false;
        overlapping.desktops = vec!["desktop-2".into()];
        assert!(!is_obstructed(
            &[overlapping],
            &HashSet::from(["desktop-1".into()]),
            dock,
            0,
            false,
        ));
    }

    #[test]
    fn dodge_clearance_detects_nearby_windows() {
        let dock = Rect {
            x: 400,
            y: 900,
            width: 600,
            height: 80,
        };
        let nearby = task(Rect {
            x: 500,
            y: 881,
            width: 300,
            height: 12,
        });
        assert!(!is_obstructed(
            std::slice::from_ref(&nearby),
            &HashSet::new(),
            dock,
            0,
            false,
        ));
        assert!(is_obstructed(
            std::slice::from_ref(&nearby),
            &HashSet::new(),
            dock,
            8,
            false,
        ));

        // Show Desktop clears the screen: the same overlapping window stops
        // counting, so a dodged dock slides back in for the duration.
        assert!(!is_obstructed(&[nearby], &HashSet::new(), dock, 8, true));
    }
}
