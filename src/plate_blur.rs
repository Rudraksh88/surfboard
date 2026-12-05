//! The dock plate's blur shape in Better Blur DX.
//!
//! When the loaded effect can shape a published surface by its own alpha with
//! an exact antialiased rim (capability `alpha-threshold-rim`), the plate is
//! published as kind `alpha-threshold` at its fill opacity: the blur is then
//! the painted plate pixel for pixel, like the stacks' Fan and Grid. The
//! effect's own superellipse only approximates the plate's cubic corners and
//! reached up to 0.28 device px past them, a blur fringe outside the outline.
//! The published inset is where the paint starts inside the surface (half the
//! Glass ring's width): the effect clips coverage to that rect, which keeps
//! the straight sides exact although the ring is thinner than a device pixel
//! there and no pixel shows its full alpha (`alpha-threshold-inset`).
//! An older effect, the alpha mask switched off, or a fill too faint to carry
//! the shape clears the published shape instead, and the kwinrc squircle
//! override (`sync_better_blur_settings`) applies again.
//!
//! The same publish also gives the edit dialog (`surfboard-dialog`) its
//! shape. Its card carries a large soft shadow in its own surface and asks
//! for blur with the card's squircle polygon (docs/unified-dialog.md). Under
//! the effect's global alpha mask a self-blurring window gets its region's
//! bounding box carved by its alpha, and read plainly the shadow filled the
//! card's corners with frost: square corners. Kind `alpha-keyed` (capability
//! `alpha-keyed`) reads the alpha shadow-keyed: the card's pure black shadow
//! keys to nothing and gets no blur, and the card keeps the alpha pass's
//! antialiased corners. An effect without it gets kind `region`, the
//! client's polygon as the blur shape, stairs on the corners.
//!
//! The thumbnail popup (`surfboard-thumbnailer`) wears the Grid panel's
//! painter with its own or the plate's glass, and like the Grid it is
//! published as `alpha-threshold` at its fill: its blur is its painted pixels
//! at whatever corner radius it has. Without the alpha mask it gets the
//! effect's pointed mask published with its radius and corner exponent, and
//! without published shapes at all the kwinrc `pointed` row.
//!
//! Published shapes live only in the running effect instance, which announces
//! every load (and every KWin start) with `surfaceShapesReset`; a watcher
//! thread turns that signal into a republish.

use std::time::Duration;

use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::MatchRule;

const SERVICE: &str = "org.kde.KWin";
const PATH: &str = "/org/kde/KWin/Effects/BetterBlurDX";
const INTERFACE: &str = "org.kde.KWin.Effects.BetterBlurDX";
const APP_ID: &str = "surfboard-plate";
const DIALOG_APP_ID: &str = "surfboard-dialog";
const POPUP_APP_ID: &str = "surfboard-thumbnailer";
/// Below this fill the plate's alpha is too faint to shape its blur (the
/// effect treats alpha under 0.02 as transparent and its rim test needs room
/// above that), so a near-clear plate keeps the squircle mask.
const MIN_FILL_OPACITY: f64 = 0.05;

/// What the plate paints: its fill opacity and the logical inset of its
/// outermost painted edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatePaint {
    pub fill: f64,
    pub inset: f64,
}

/// What the thumbnail popup paints (docs/thumbnail-popup.md, "Appearance"):
/// its fill opacity, and for the pointed fallback its corner radius, the
/// superellipse exponent matching its cubic corner and the painter's inset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupPaint {
    pub fill: f64,
    pub radius: f64,
    pub exponent: f64,
    pub inset: f64,
}

enum Event {
    Paint(PlatePaint),
    Popup(PopupPaint),
    Reset,
}

#[derive(Debug, PartialEq)]
enum Action {
    /// Publish `alpha-threshold` with this saturation alpha T and inset.
    Alpha(f64, f64),
    /// Leave the plate to the kwinrc squircle override, with the reason.
    Squircle(&'static str),
}

fn decide(capabilities: &[String], paint: PlatePaint) -> Action {
    let PlatePaint { fill, inset } = paint;
    let has = |token: &str| capabilities.iter().any(|c| c == token);
    if !has("alpha-threshold-rim") {
        Action::Squircle("the effect has no exact alpha rim")
    } else if !has("alpha-mask-enabled") {
        Action::Squircle("the effect's alpha mask is switched off")
    } else if !(fill >= MIN_FILL_OPACITY) {
        Action::Squircle("the plate fill is too faint to shape its blur")
    } else {
        let inset = if inset.is_finite() { inset.clamp(0.0, 64.0) } else { 0.0 };
        Action::Alpha(fill.min(1.0), inset)
    }
}

#[derive(Debug, PartialEq)]
enum PopupAction {
    /// Publish `alpha-threshold` at the popup's fill: its blur is its own
    /// painted pixels, as the Grid panel's (same painter, same rule).
    Alpha(f64),
    /// Publish `pointed` with this body radius, exponent and inset: the
    /// effect's own pointed mask, shaped like the popup's corner.
    Pointed { radius: f64, exponent: f64, inset: f64 },
    /// No published shape: the kwinrc `pointed` row applies.
    Kwinrc(&'static str),
}

fn decide_popup(capabilities: &[String], paint: PopupPaint) -> PopupAction {
    let has = |token: &str| capabilities.iter().any(|c| c == token);
    let finite = |value: f64, fallback: f64| if value.is_finite() { value } else { fallback };
    if has("alpha-threshold-rim") && has("alpha-mask-enabled") && paint.fill >= MIN_FILL_OPACITY {
        PopupAction::Alpha(paint.fill.min(1.0))
    } else if has("surface-shape") {
        PopupAction::Pointed {
            radius: finite(paint.radius, 10.0).clamp(0.0, 512.0),
            exponent: finite(paint.exponent, 2.0).clamp(2.0, 8.0),
            inset: finite(paint.inset, 1.0).clamp(0.0, 64.0),
        }
    } else {
        PopupAction::Kwinrc("the effect publishes no surface shapes")
    }
}

/// Starts the publisher; send the plate's paint on every surface settings
/// change, and the popup's on every change to it or the plate it matches.
/// Sends never block, and bursts coalesce to the newest. Clones feed the
/// same publisher.
#[derive(Clone)]
pub struct PlateBlur(async_channel::Sender<Event>);

impl PlateBlur {
    pub fn spawn() -> Self {
        let (tx, rx) = async_channel::unbounded();
        let resets = tx.clone();
        std::thread::spawn(move || watch_resets(resets));
        std::thread::spawn(move || run(rx));
        Self(tx)
    }

    pub fn paint(&self, paint: PlatePaint) {
        let _ = self.0.try_send(Event::Paint(paint));
    }

    pub fn popup(&self, paint: PopupPaint) {
        let _ = self.0.try_send(Event::Popup(paint));
    }
}

fn run(rx: async_channel::Receiver<Event>) {
    let mut paint = None;
    let mut popup = None;
    let mut connection: Option<Connection> = None;
    let mut reported = String::new();
    let mut reported_popup = String::new();
    while let Ok(mut event) = rx.recv_blocking() {
        // Only what changed is republished; a reset republishes both.
        let (mut plate_due, mut popup_due) = (false, false);
        loop {
            match event {
                Event::Paint(next) => {
                    paint = Some(next);
                    plate_due = true;
                }
                Event::Popup(next) => {
                    popup = Some(next);
                    popup_due = true;
                }
                Event::Reset => (plate_due, popup_due) = (true, true),
            }
            match rx.try_recv() {
                Ok(next) => event = next,
                Err(_) => break,
            }
        }
        if connection.is_none() {
            connection = Connection::session().ok();
        }
        if let (true, Some(popup)) = (popup_due, popup) {
            let line = match connection.as_ref().map(|bus| sync_popup(bus, popup)) {
                Some(Ok(PopupAction::Alpha(threshold))) => {
                    format!("thumbnail popup blur follows its own alpha (T = {threshold})")
                }
                Some(Ok(PopupAction::Pointed { radius, exponent, .. })) => {
                    format!("thumbnail popup blur uses the pointed mask (radius {radius}, exponent {exponent:.3})")
                }
                Some(Ok(PopupAction::Kwinrc(reason))) => {
                    format!("thumbnail popup blur uses the kwinrc pointed row: {reason}")
                }
                Some(Err(error)) => format!("thumbnail popup blur shape not published: {error}"),
                None => "thumbnail popup blur shape not published: no session bus".into(),
            };
            if line != reported_popup {
                eprintln!("[surfaces] {line}");
                reported_popup = line;
            }
        }
        // Nothing to publish before the host has told us the paint.
        let Some(paint) = paint.filter(|_| plate_due) else { continue };
        let outcome = match connection.as_ref() {
            Some(bus) => sync(bus, paint),
            None => Err("no session bus".into()),
        };
        let line = match outcome {
            Ok(Action::Alpha(threshold, inset)) => {
                format!("plate blur follows its own alpha (T = {threshold}, inset {inset})")
            }
            Ok(Action::Squircle(reason)) => format!("plate blur uses the squircle mask: {reason}"),
            // The effect is not loaded yet (login) or KWin restarts: its
            // surfaceShapesReset brings us back here once it is up.
            Err(error) => format!("plate blur shape not published: {error}"),
        };
        if line != reported {
            eprintln!("[surfaces] {line}");
            reported = line;
        }
    }
}

fn sync(bus: &Connection, paint: PlatePaint) -> Result<Action, String> {
    let proxy = Proxy::new(bus, SERVICE, PATH, INTERFACE).map_err(|e| e.to_string())?;
    let capabilities: Vec<String> = proxy.call("capabilities", &()).map_err(|e| e.to_string())?;
    let action = decide(&capabilities, paint);
    match action {
        Action::Alpha(threshold, inset) => {
            // kind alpha-threshold carries T in `radius`; exponent and arrow
            // are unused. An effect without alpha-threshold-inset ignores it.
            let accepted: bool = proxy
                .call("setSurfaceShape", &(APP_ID, "alpha-threshold", threshold, 0.0, -1.0, inset))
                .map_err(|e| e.to_string())?;
            if !accepted {
                return Err("the effect rejected the alpha-threshold shape".into());
            }
        }
        // False just means nothing was published.
        Action::Squircle(_) => {
            let _: bool = proxy.call("clearSurfaceShape", &(APP_ID,)).map_err(|e| e.to_string())?;
        }
    }
    if let Some(kind) = dialog_shape(&capabilities) {
        // Neither kind takes a radius, exponent, arrow or inset.
        let accepted: bool = proxy
            .call("setSurfaceShape", &(DIALOG_APP_ID, kind, -1.0, -1.0, -1.0, -1.0))
            .map_err(|e| e.to_string())?;
        if !accepted {
            return Err(format!("the effect rejected the dialog's {kind} shape"));
        }
    }
    Ok(action)
}

fn sync_popup(bus: &Connection, paint: PopupPaint) -> Result<PopupAction, String> {
    let proxy = Proxy::new(bus, SERVICE, PATH, INTERFACE).map_err(|e| e.to_string())?;
    let capabilities: Vec<String> = proxy.call("capabilities", &()).map_err(|e| e.to_string())?;
    let action = decide_popup(&capabilities, paint);
    let accepted: bool = match action {
        // T travels in `radius`; inset 0 clips nothing, as for the Grid.
        PopupAction::Alpha(threshold) => proxy
            .call("setSurfaceShape", &(POPUP_APP_ID, "alpha-threshold", threshold, 0.0, -1.0, 0.0))
            .map_err(|e| e.to_string())?,
        // The arrow stays mined from the popup's two-rect region (-1).
        PopupAction::Pointed { radius, exponent, inset } => proxy
            .call("setSurfaceShape", &(POPUP_APP_ID, "pointed", radius, exponent, -1.0, inset))
            .map_err(|e| e.to_string())?,
        PopupAction::Kwinrc(_) => return Ok(action),
    };
    if !accepted {
        return Err("the effect rejected the thumbnail popup's shape".into());
    }
    Ok(action)
}

/// The dialog's published kind. Only an effect that shapes self-blurring
/// windows by their alpha needs one (without the alpha mask the region is used
/// as is): `alpha-keyed` where it reads alpha shadow-keyed, else the polygon
/// pinned as `region`.
fn dialog_shape(capabilities: &[String]) -> Option<&'static str> {
    let has = |token: &str| capabilities.iter().any(|c| c == token);
    if !(has("surface-shape") && has("alpha-mask-enabled")) {
        return None;
    }
    Some(if has("alpha-keyed") { "alpha-keyed" } else { "region" })
}

fn watch_resets(tx: async_channel::Sender<Event>) {
    while !tx.is_closed() {
        let watched = (|| -> zbus::Result<()> {
            let connection = Connection::session()?;
            let rule = MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .interface(INTERFACE)?
                .member("surfaceShapesReset")?
                .path(PATH)?
                .build();
            for message in MessageIterator::for_match_rule(rule, &connection, Some(8))? {
                if message.is_ok() && tx.try_send(Event::Reset).is_err() {
                    break;
                }
            }
            Ok(())
        })();
        if let Err(error) = watched {
            eprintln!("[surfaces] plate blur reset watcher: {error}");
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(tokens: &[&str]) -> Vec<String> {
        tokens.iter().map(|t| t.to_string()).collect()
    }

    fn paint(fill: f64) -> PlatePaint {
        PlatePaint { fill, inset: 0.32 }
    }

    #[test]
    fn publishes_the_fill_alpha_when_the_effect_has_an_exact_rim() {
        let full = caps(&["api=1", "alpha-threshold", "alpha-threshold-rim", "alpha-mask-enabled"]);
        assert_eq!(decide(&full, paint(0.3)), Action::Alpha(0.3, 0.32));
        assert_eq!(decide(&full, paint(1.4)), Action::Alpha(1.0, 0.32));
        let bad_inset = PlatePaint { fill: 0.3, inset: f64::NAN };
        assert_eq!(decide(&full, bad_inset), Action::Alpha(0.3, 0.0));
    }

    #[test]
    fn the_dialog_is_shadow_keyed_or_keeps_its_polygon_under_the_alpha_mask() {
        let keyed = caps(&["api=1", "surface-shape", "alpha-mask", "alpha-mask-enabled", "alpha-keyed"]);
        assert_eq!(dialog_shape(&keyed), Some("alpha-keyed"));
        let older = caps(&["api=1", "surface-shape", "alpha-mask", "alpha-mask-enabled"]);
        assert_eq!(dialog_shape(&older), Some("region"));
        assert_eq!(dialog_shape(&caps(&["api=1", "surface-shape", "alpha-mask", "alpha-keyed"])), None);
        assert_eq!(dialog_shape(&caps(&["alpha-mask-enabled", "alpha-keyed"])), None);
    }

    #[test]
    fn the_popup_follows_its_alpha_or_the_pointed_mask() {
        let paint = PopupPaint { fill: 0.3, radius: 10.0, exponent: 2.9, inset: 1.0 };
        let full = caps(&["surface-shape", "alpha-threshold", "alpha-threshold-rim", "alpha-mask-enabled"]);
        assert_eq!(decide_popup(&full, paint), PopupAction::Alpha(0.3));
        assert_eq!(decide_popup(&full, PopupPaint { fill: 1.5, ..paint }), PopupAction::Alpha(1.0));
        // Too faint to carry its shape, the mask off, or no exact rim: the
        // effect's own pointed mask, shaped like the popup.
        let pointed = PopupAction::Pointed { radius: 10.0, exponent: 2.9, inset: 1.0 };
        assert_eq!(decide_popup(&full, PopupPaint { fill: 0.049, ..paint }), pointed);
        assert_eq!(decide_popup(&caps(&["surface-shape", "alpha-threshold-rim"]), paint), pointed);
        assert_eq!(decide_popup(&caps(&["surface-shape", "alpha-mask-enabled"]), paint), pointed);
        let wild = PopupPaint { fill: f64::NAN, radius: f64::INFINITY, exponent: 40.0, inset: -3.0 };
        assert_eq!(
            decide_popup(&full, wild),
            PopupAction::Pointed { radius: 10.0, exponent: 8.0, inset: 0.0 }
        );
        assert!(matches!(decide_popup(&caps(&["api=1"]), paint), PopupAction::Kwinrc(_)));
    }

    #[test]
    fn falls_back_to_the_squircle_mask() {
        let no_rim = caps(&["alpha-threshold", "alpha-mask-enabled"]);
        assert!(matches!(decide(&no_rim, paint(0.3)), Action::Squircle(_)));
        let mask_off = caps(&["alpha-threshold", "alpha-threshold-rim"]);
        assert!(matches!(decide(&mask_off, paint(0.3)), Action::Squircle(_)));
        let full = caps(&["alpha-threshold-rim", "alpha-mask-enabled"]);
        assert!(matches!(decide(&full, paint(0.0)), Action::Squircle(_)));
        assert!(matches!(decide(&full, paint(0.049)), Action::Squircle(_)));
        assert!(matches!(decide(&full, paint(f64::NAN)), Action::Squircle(_)));
        assert_eq!(decide(&full, paint(0.05)), Action::Alpha(0.05, 0.32));
    }
}
