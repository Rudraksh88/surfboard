//! Reversible tooltip fade, sampled on GTK's frame clock.

const FADE_IN_US: i64 = 220_000;
const FADE_OUT_US: i64 = 220_000;

#[derive(Clone, Copy, Debug, Default)]
pub struct Fade {
    from: f64,
    to: f64,
    started_us: i64,
    duration_us: i64,
}

impl Fade {
    pub fn retarget(&mut self, visible: bool, now_us: i64) {
        let to = if visible { 1.0 } else { 0.0 };
        // Position/text updates must not keep restarting the fade.
        if self.to == to {
            return;
        }
        self.from = self.value(now_us);
        self.to = to;
        self.started_us = now_us;
        let duration = if visible { FADE_IN_US } else { FADE_OUT_US };
        self.duration_us = (duration as f64 * (self.to - self.from).abs()).round() as i64;
    }

    pub fn value(self, now_us: i64) -> f64 {
        if self.finished(now_us) {
            return self.to;
        }
        let progress =
            ((now_us - self.started_us) as f64 / self.duration_us as f64).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - progress).powi(3);
        self.from + (self.to - self.from) * eased
    }

    pub fn finished(self, now_us: i64) -> bool {
        self.duration_us == 0 || now_us.saturating_sub(self.started_us) >= self.duration_us
    }

    pub fn hidden(self, now_us: i64) -> bool {
        self.to == 0.0 && self.finished(now_us)
    }
}

#[cfg(test)]
mod tests {
    use super::Fade;

    #[test]
    fn fade_reaches_exact_endpoints_before_parking() {
        let mut fade = Fade::default();
        assert!(fade.hidden(0));
        fade.retarget(true, 0);
        assert_eq!(fade.value(0), 0.0);
        assert!(fade.value(110_000) > 0.0 && fade.value(110_000) < 1.0);
        assert!(!fade.finished(219_999));
        assert_eq!(fade.value(220_000), 1.0);
        assert!(!fade.hidden(220_000));
        fade.retarget(false, 220_000);
        assert_eq!(fade.value(220_000), 1.0);
        assert!(!fade.hidden(439_999));
        assert_eq!(fade.value(440_000), 0.0);
        assert!(fade.hidden(440_000));
    }

    #[test]
    fn moving_between_icons_does_not_restart_the_fade() {
        let mut fade = Fade::default();
        fade.retarget(true, 0);
        for now in [20_000, 80_000, 140_000, 200_000] {
            fade.retarget(true, now);
        }
        assert_eq!(fade.value(220_000), 1.0);
        assert!(fade.finished(220_000));
    }

    #[test]
    fn reentry_reverses_without_a_jump_or_a_stale_hide() {
        let mut fade = Fade::default();
        fade.retarget(true, 0);
        fade.retarget(false, 220_000);
        let halfway_out = fade.value(300_000);
        fade.retarget(true, 300_000);
        assert_eq!(fade.value(300_000), halfway_out);
        assert!(fade.value(310_000) > halfway_out);
        assert!(!fade.hidden(440_000));
        assert_eq!(fade.value(520_000), 1.0);
    }

    #[test]
    fn cancelled_before_first_frame_can_park_immediately() {
        let mut fade = Fade::default();
        fade.retarget(true, 0);
        fade.retarget(false, 0);
        assert_eq!(fade.value(0), 0.0);
        assert!(fade.hidden(0));
    }
}
