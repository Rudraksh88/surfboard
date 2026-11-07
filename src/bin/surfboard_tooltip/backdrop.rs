//! Dark tooltip text over light backdrops (docs/adaptive-dots.md, "Tooltip
//! text"), as the dock's dots turn plus-darker.
//!
//! Better Blur DX's backdrop probe (capability `surface-probe`) reads the
//! blurred backdrop behind this window along the text band whenever the effect
//! re-blurs it (the tooltip shows, moves or changes) and signals only on
//! change: nothing runs while no tooltip shows. The tooltip sits below the
//! dock's own surfaces, so what it reads is only what is behind it. The text
//! turns dark where the tooltip's fill over that backdrop is light, with the
//! dots' gap against flicker (stacks/ui/dock/lib/vibrancy.mjs).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::MatchRule;

const SERVICE: &str = "org.kde.KWin";
const PATH: &str = "/org/kde/KWin/Effects/BetterBlurDX";
const INTERFACE: &str = "org.kde.KWin.Effects.BetterBlurDX";

/// The text goes dark from this luma under it and light again below
/// LIGHT_BELOW. The dock dots switch at 0.56 / 0.44 (lib/vibrancy.mjs); the
/// text stays white a little longer (user, 2026-11-07): with the default
/// fill (#323232 at 0.32) dark from a backdrop of about 0.82, light again
/// below about 0.64.
pub const DARK_FROM: f64 = 0.62;
pub const LIGHT_BELOW: f64 = 0.50;

/// The strip: wider than any tooltip (bins past the window read -1), one
/// text line tall from the top padding, 16 px bins.
const STRIP_WIDTH: f64 = 2048.0;
const TEXT_LINE: f64 = 20.0;
const BINS: i32 = 128;

/// The next dark state for text over `light` (luma under the text); an
/// unknown reading keeps the current one.
pub fn next_dark(dark: bool, light: f64) -> bool {
    if !light.is_finite() || light < 0.0 {
        dark
    } else if dark {
        light >= LIGHT_BELOW
    } else {
        light >= DARK_FROM
    }
}

/// What the text sits on: the tooltip's fill over the probed backdrop.
pub fn under_text(backdrop: f64, fill_rgb: (f64, f64, f64), fill_opacity: f64) -> f64 {
    let a = fill_opacity.clamp(0.0, 1.0);
    let fill = 0.2126 * fill_rgb.0 + 0.7152 * fill_rgb.1 + 0.0722 * fill_rgb.2;
    backdrop * (1.0 - a) + fill * a
}

/// The mean of the bins on the window (bins past it read -1).
pub fn mean_on_window(luma: &[f64]) -> Option<f64> {
    let on: Vec<f64> = luma.iter().copied().filter(|v| v.is_finite() && *v >= 0.0).collect();
    (!on.is_empty()).then(|| on.iter().sum::<f64>() / on.len() as f64)
}

/// The class KWin gives this window: its executable's name.
fn app_id() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.file_name()?.to_string_lossy().into_owned())
}

/// The probe's registration: the strip follows the tooltip's top padding.
#[derive(Clone)]
pub struct Probe {
    app_id: Arc<String>,
    padding_y: Arc<AtomicU64>,
}

impl Probe {
    /// Registers the strip and sends each reading's backdrop luma (the mean
    /// over the window), wrapped by `wrap`, to `readings`. Threads end when
    /// it closes.
    pub fn spawn<T: Send + 'static>(
        padding_y: f64,
        readings: async_channel::Sender<T>,
        wrap: fn(f64) -> T,
    ) -> Option<Self> {
        let probe = Self {
            app_id: Arc::new(app_id()?),
            padding_y: Arc::new(AtomicU64::new(padding_y.to_bits())),
        };
        let resets = probe.clone();
        let closed = readings.clone();
        // Register now and again after every effect (re)load.
        std::thread::spawn(move || {
            while !closed.is_closed() {
                resets.register();
                let _ = watch("surfaceShapesReset", "", |_| {
                    resets.register();
                    !closed.is_closed()
                });
                std::thread::sleep(Duration::from_secs(5));
            }
        });
        let app_id = probe.app_id.clone();
        std::thread::spawn(move || {
            while !readings.is_closed() {
                let _ = watch("surfaceProbe", &app_id, |message| {
                    if let Ok((_, luma)) = message.body().deserialize::<(String, Vec<f64>)>() {
                        if let Some(mean) = mean_on_window(&luma) {
                            return readings.send_blocking(wrap(mean)).is_ok();
                        }
                    }
                    true
                });
                std::thread::sleep(Duration::from_secs(5));
            }
        });
        Some(probe)
    }

    /// A new top padding (Settings): move the strip. Rare; off the GTK thread.
    pub fn set_padding_y(&self, padding_y: f64) {
        if self.padding_y.swap(padding_y.to_bits(), Ordering::Relaxed) != padding_y.to_bits() {
            let probe = self.clone();
            std::thread::spawn(move || probe.register());
        }
    }

    fn register(&self) {
        let registered = (|| -> zbus::Result<bool> {
            let bus = Connection::session()?;
            let proxy = Proxy::new(&bus, SERVICE, PATH, INTERFACE)?;
            let capabilities: Vec<String> = proxy.call("capabilities", &())?;
            if !capabilities.iter().any(|c| c == "surface-probe") {
                return Ok(false);
            }
            let padding_y = f64::from_bits(self.padding_y.load(Ordering::Relaxed));
            proxy.call(
                "setSurfaceProbe",
                &(self.app_id.as_str(), 0.0, padding_y.max(0.0), STRIP_WIDTH, TEXT_LINE, BINS),
            )
        })();
        if let Err(error) = registered {
            eprintln!("[tooltip] backdrop probe: {error}");
        }
    }
}

/// Feed the effect's `member` signals (only this app's, when `arg0` is
/// given) to `each` until it returns false or the bus drops.
fn watch(member: &str, arg0: &str, mut each: impl FnMut(&zbus::Message) -> bool) -> zbus::Result<()> {
    let bus = Connection::session()?;
    let mut rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(INTERFACE)?
        .path(PATH)?
        .member(member)?;
    if !arg0.is_empty() {
        rule = rule.arg(0, arg0)?;
    }
    for message in MessageIterator::for_match_rule(rule.build(), &bus, Some(8))? {
        let Ok(message) = message else { continue };
        if !each(&message) {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_goes_dark_over_light_with_a_gap() {
        assert!(!next_dark(false, 0.3));
        assert!(!next_dark(false, DARK_FROM - 0.01));
        assert!(next_dark(false, DARK_FROM));
        assert!(next_dark(true, 0.5));
        assert!(!next_dark(false, 0.5));
        assert!(!next_dark(true, LIGHT_BELOW - 0.01));
        assert!(next_dark(true, f64::NAN));
        assert!(!next_dark(false, -1.0));
    }

    #[test]
    fn the_fill_darkens_the_backdrop_under_the_text() {
        // Black at 0.3 over white: 0.7.
        assert!((under_text(1.0, (0.0, 0.0, 0.0), 0.3) - 0.7).abs() < 1e-12);
        assert_eq!(under_text(0.5, (1.0, 1.0, 1.0), 0.0), 0.5);
        assert!((under_text(0.0, (1.0, 1.0, 1.0), 1.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn bins_off_the_window_do_not_count() {
        assert_eq!(mean_on_window(&[-1.0, 0.2, 0.4, -1.0]), Some(0.30000000000000004));
        assert_eq!(mean_on_window(&[-1.0, -1.0]), None);
        assert_eq!(mean_on_window(&[]), None);
    }
}
