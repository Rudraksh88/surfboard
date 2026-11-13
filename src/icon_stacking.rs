//! Map order of the plate and the dock surface's icon window (ZPR-25;
//! docs/qml-dock-port.md "Output loss"). Both sit on KWin's Top layer, which
//! stacks same-layer surfaces by map order, so the icons must map after the
//! plate: at startup, and again whenever either surface is made anew.
//!
//! When an output goes away (a VT switch, a monitor unplugged or disabled)
//! KWin destroys the layer surfaces on it. gtk-layer-shell maps the plate again
//! by itself, on top of the icons; Quickshell only closes the icon window. The
//! plate announces every map (`PLATE_MAPPED`, after the new surface painted)
//! and unmap (`PLATE_UNMAPPED`) on stdout; the dock reports a lost icon window
//! (`surfacelost`). This state decides when the icons map again.

use std::time::Duration;

/// One line of the plate's stdout handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlateLine {
    Mapped,
    Unmapped,
}

pub fn parse_plate_line(line: &str) -> Option<PlateLine> {
    match line.trim() {
        "PLATE_MAPPED" => Some(PlateLine::Mapped),
        "PLATE_UNMAPPED" => Some(PlateLine::Unmapped),
        _ => None,
    }
}

/// What the host tells the dock surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    /// The first map: `setIconsStacked` (the surface maps its window).
    Stack,
    /// Map the icon window again, above the plate: `restackIcons`.
    Restack,
    /// The icons lost their surface while the plate looks mapped: ask
    /// [`IconStacking::restack_due`] after this delay. The plate's own unmap
    /// may still be on its way (the two reports race through separate pipes),
    /// and a plate that goes down meanwhile is waited for instead.
    RestackAfter(Duration),
}

/// First wait after a lost icon window with the plate up; doubled for each
/// further loss before the plate maps again, up to the cap, so a compositor
/// that keeps closing the new window cannot drive a tight loop.
const RESTACK_WAIT: Duration = Duration::from_millis(500);
const RESTACK_WAIT_MAX: Duration = Duration::from_secs(8);

#[derive(Debug, Default)]
pub struct IconStacking {
    /// The first map happened (or there was no plate to wait for).
    stacked: bool,
    /// The plate's surface is mapped, as far as its last line says.
    plate_up: bool,
    /// The dock reported its icon window lost and it has not been re-mapped.
    icons_lost: bool,
    /// Losses answered by a delayed restack since the plate last mapped.
    lost_streak: u32,
}

impl IconStacking {
    pub fn stacked(&self) -> bool {
        self.stacked
    }

    pub fn plate_mapped(&mut self) -> Action {
        self.plate_up = true;
        self.icons_lost = false;
        self.lost_streak = 0;
        if !self.stacked {
            self.stacked = true;
            return Action::Stack;
        }
        // A re-map: the plate now covers the icons, lost or not.
        Action::Restack
    }

    pub fn plate_unmapped(&mut self) -> Action {
        self.plate_up = false;
        Action::None
    }

    /// The plate exited, or its stdout closed: nothing left to stack against.
    pub fn plate_gone(&mut self) -> Action {
        self.plate_up = false;
        if !self.stacked {
            self.stacked = true;
            return Action::Stack;
        }
        if std::mem::take(&mut self.icons_lost) {
            return Action::Restack;
        }
        Action::None
    }

    /// The dock's icon window lost its surface.
    pub fn icons_lost(&mut self) -> Action {
        if !self.stacked {
            // Not mapped yet by design; the first map shows it.
            return Action::None;
        }
        self.icons_lost = true;
        if !self.plate_up {
            // The plate's next map restacks.
            return Action::None;
        }
        let wait = RESTACK_WAIT
            .saturating_mul(1 << self.lost_streak.min(8))
            .min(RESTACK_WAIT_MAX);
        self.lost_streak += 1;
        Action::RestackAfter(wait)
    }

    /// A [`Action::RestackAfter`] wait ended.
    pub fn restack_due(&mut self) -> Action {
        if self.icons_lost && self.plate_up {
            self.icons_lost = false;
            return Action::Restack;
        }
        Action::None
    }

    /// A new dock surface process maps its own window on `setIconsStacked`.
    pub fn dock_restarted(&mut self) {
        self.icons_lost = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plate_lines_parse_and_ignore_everything_else() {
        assert_eq!(parse_plate_line("PLATE_MAPPED\n"), Some(PlateLine::Mapped));
        assert_eq!(
            parse_plate_line(" PLATE_UNMAPPED"),
            Some(PlateLine::Unmapped)
        );
        assert_eq!(parse_plate_line("[plate] surface re-mapped (2)"), None);
        assert_eq!(parse_plate_line(""), None);
    }

    #[test]
    fn first_map_stacks_and_every_later_map_restacks() {
        let mut state = IconStacking::default();
        assert!(!state.stacked());
        assert_eq!(state.plate_mapped(), Action::Stack);
        assert!(state.stacked());
        // An output removed elsewhere: gtk-layer-shell re-maps the plate
        // while the icon window survives, now under it.
        assert_eq!(state.plate_unmapped(), Action::None);
        assert_eq!(state.plate_mapped(), Action::Restack);
        assert_eq!(state.plate_mapped(), Action::Restack);
    }

    #[test]
    fn a_plate_without_a_map_releases_the_icons_once() {
        let mut state = IconStacking::default();
        assert_eq!(state.plate_gone(), Action::Stack);
        assert!(state.stacked());
        assert_eq!(state.plate_gone(), Action::None);
    }

    #[test]
    fn icons_lost_with_the_plate_down_wait_for_its_map() {
        // The live stall (2026-11-13): every output gone, both surfaces
        // destroyed; the plate comes back first and the icons follow it.
        let mut state = IconStacking::default();
        state.plate_mapped();
        assert_eq!(state.plate_unmapped(), Action::None);
        assert_eq!(state.icons_lost(), Action::None);
        assert_eq!(state.plate_mapped(), Action::Restack);
        assert_eq!(state.restack_due(), Action::None);
    }

    #[test]
    fn a_loss_reported_before_the_plate_unmap_waits_then_yields_to_it() {
        let mut state = IconStacking::default();
        state.plate_mapped();
        assert_eq!(state.icons_lost(), Action::RestackAfter(RESTACK_WAIT));
        assert_eq!(state.plate_unmapped(), Action::None);
        assert_eq!(state.restack_due(), Action::None);
        assert_eq!(state.plate_mapped(), Action::Restack);
    }

    #[test]
    fn icons_lost_alone_restack_after_the_wait() {
        let mut state = IconStacking::default();
        state.plate_mapped();
        assert_eq!(state.icons_lost(), Action::RestackAfter(RESTACK_WAIT));
        assert_eq!(state.restack_due(), Action::Restack);
        // A second timer for the same loss finds nothing to do.
        assert_eq!(state.restack_due(), Action::None);
    }

    #[test]
    fn repeated_losses_back_off_until_the_plate_maps() {
        let mut state = IconStacking::default();
        state.plate_mapped();
        let mut waits = Vec::new();
        for _ in 0..6 {
            match state.icons_lost() {
                Action::RestackAfter(wait) => waits.push(wait),
                other => panic!("unexpected {other:?}"),
            }
            assert_eq!(state.restack_due(), Action::Restack);
        }
        assert_eq!(
            waits,
            [500, 1000, 2000, 4000, 8000, 8000].map(Duration::from_millis)
        );
        assert_eq!(state.plate_mapped(), Action::Restack);
        assert_eq!(state.icons_lost(), Action::RestackAfter(RESTACK_WAIT));
    }

    #[test]
    fn a_loss_before_the_first_map_is_left_to_it() {
        let mut state = IconStacking::default();
        assert_eq!(state.icons_lost(), Action::None);
        assert_eq!(state.plate_mapped(), Action::Stack);
        assert_eq!(state.restack_due(), Action::None);
    }

    #[test]
    fn a_lost_window_restacks_when_the_plate_exits() {
        let mut state = IconStacking::default();
        state.plate_mapped();
        state.plate_unmapped();
        state.icons_lost();
        assert_eq!(state.plate_gone(), Action::Restack);
    }

    #[test]
    fn a_restarted_dock_is_no_longer_lost() {
        let mut state = IconStacking::default();
        state.plate_mapped();
        assert_eq!(state.icons_lost(), Action::RestackAfter(RESTACK_WAIT));
        state.dock_restarted();
        assert_eq!(state.restack_due(), Action::None);
        assert!(state.stacked());
    }
}
