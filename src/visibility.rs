use std::collections::HashSet;

use crate::wl::{Task, WindowGeometry};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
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
            state: 0,
            desktops: Vec::new(),
            geometry: WindowGeometry {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            },
        }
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
