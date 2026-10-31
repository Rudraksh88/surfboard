//! The page's `system-ui` on the GTK side (docs/qml-dock-port.md, slice 2).
//!
//! The page measures tooltip names in CSS `system-ui`, and the tooltip helper
//! draws them in it; on the GTK side that is a fontconfig alias Pango resolves
//! (Adwaita Sans on the user's system), not GTK's font name (GitLab Sans there).
//! The host sends this family to the QML surface, which measures in it.

use gtk4::pango;
use gtk4::prelude::*;

/// The family Pango actually loads for `system-ui`.
pub fn system_family() -> String {
    let context = gtk4::Label::new(None).pango_context();
    let font = context.load_font(&pango::FontDescription::from_string("system-ui 14px"));
    font.and_then(|font| font.describe().family().map(|family| family.to_string()))
        .filter(|family| !family.is_empty() && family != "system-ui")
        .unwrap_or_else(|| "sans-serif".to_string())
}

/// Diagnostics (`surfboard --measure-tooltip NAME…`): a name's advance in the
/// page's tooltip font (system-ui, weight 660, 14 px, −0.2 px letter-spacing)
/// as Pango sets it, in logical px.
pub fn text_width(name: &str) -> f64 {
    let layout = gtk4::Label::new(None).create_pango_layout(Some(name));
    let mut font = pango::FontDescription::new();
    font.set_family(&system_family());
    font.set_weight(pango::Weight::__Unknown(660));
    font.set_absolute_size(14.0 * pango::SCALE as f64);
    layout.set_font_description(Some(&font));
    let attributes = pango::AttrList::new();
    attributes.insert(pango::AttrInt::new_letter_spacing((-0.2 * pango::SCALE as f64).round() as i32));
    layout.set_attributes(Some(&attributes));
    layout.size().0 as f64 / pango::SCALE as f64
}
