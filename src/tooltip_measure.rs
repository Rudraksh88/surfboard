//! The page's `system-ui`, without Pango (docs/qml-dock-port.md, slice 2;
//! docs/gtk-free-host.md).
//!
//! The page measures tooltip names in CSS `system-ui`, and the tooltip helper
//! draws them in it. GTK does not map `system-ui` itself: Pango hands the
//! family to fontconfig, whose `system-ui` alias (60-latin.conf here) picks
//! the face (Adwaita Sans on the user's system), not GTK's font name. So the
//! family is fontconfig's answer, asked of `fc-match` once (its family name
//! must be escaped: `fc-match system-ui` reads "system" at size "ui"). The
//! host sends it to the QML surface, which measures and draws in it.

use std::path::PathBuf;

/// Pango's `opsz` for a size without one set: the size in points (14 px at
/// 96 dpi is 10.5 pt), which the axis then clamps.
const AUTO_OPSZ: f32 = 10.5;

/// fontconfig's face for `system-ui` at 14 px: family, file, face index.
fn system_face() -> Option<&'static (String, PathBuf, u32)> {
    static FACE: std::sync::OnceLock<Option<(String, PathBuf, u32)>> = std::sync::OnceLock::new();
    FACE.get_or_init(|| {
        let out = std::process::Command::new("fc-match")
            .args(["-f", "%{family[0]}\t%{file}\t%{index}", "system\\-ui:pixelsize=14"])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        let mut parts = text.splitn(3, '\t');
        let family = parts.next()?.trim().to_string();
        let file = PathBuf::from(parts.next()?.trim());
        // A variable font's named instance rides in the high bits.
        let index = parts.next()?.trim().parse::<u32>().ok()? & 0xffff;
        Some((family, file, index))
    })
    .as_ref()
}

/// The family Pango loads for `system-ui`.
pub fn system_family() -> String {
    system_face()
        .map(|(family, _, _)| family.clone())
        .filter(|family| !family.is_empty() && family != "system-ui")
        .unwrap_or_else(|| "sans-serif".to_string())
}

/// Look the face up now, off the main thread, so the first `setSystemFont`
/// does not wait for fontconfig.
pub fn warm_up() {
    std::thread::spawn(|| {
        system_face();
    });
}

/// Diagnostics (`surfboard --measure-tooltip NAME…`): a name's advance in the
/// page's tooltip font (system-ui, weight 660, 14 px, −0.2 px letter-spacing),
/// shaped with HarfBuzz's algorithms (harfrust) as Pango shapes it, in
/// logical px: Pango spaces graphemes apart, so the line's ends get none.
pub fn text_width(name: &str) -> f64 {
    let Some((_, file, index)) = system_face() else {
        return 0.0;
    };
    let Ok(data) = std::fs::read(file) else {
        return 0.0;
    };
    use harfrust::{FontRef, ShaperData, ShaperInstance, Tag, UnicodeBuffer, Variation};
    let Ok(font) = FontRef::from_index(&data, *index) else {
        return 0.0;
    };
    let variations = [
        Variation { tag: Tag::new(b"wght"), value: 660.0 },
        Variation { tag: Tag::new(b"opsz"), value: AUTO_OPSZ },
    ];
    let instance = ShaperInstance::from_variations(&font, variations);
    let shaper_data = ShaperData::new(&font);
    let shaper = shaper_data.shaper(&font).instance(Some(&instance)).build();
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(name);
    buffer.guess_segment_properties();
    let shaped = shaper.shape(buffer, &[]);
    let scale = 14.0 / shaper.units_per_em() as f64;
    // Pango's letter-spacing is in its units: −0.2 px rounds to −205/1024.
    let spacing = (-0.2f64 * 1024.0).round() / 1024.0;
    let advances: Vec<f64> = shaped.glyph_positions().iter().map(|pos| pos.x_advance as f64 * scale).collect();
    if advances.is_empty() {
        return 0.0;
    }
    advances.iter().sum::<f64>() + spacing * (advances.len() - 1) as f64
}
