//! The icons of the window.
//!
//! They are glyphs of the Lucide icon font (ISC licence, in `assets/icons/`),
//! cut down to the ones used here. To add one, look its code up in Lucide's
//! `font/info.json` and make the subset again:
//! `pyftsubset lucide.ttf --unicodes=<codes> --output-file=lucide-subset.ttf`.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontTweak};

pub const FRAMING: char = '\u{e374}';
pub const IMAGE: char = '\u{e0f9}';
pub const LIGHT: char = '\u{e17b}';
pub const PROFILES: char = '\u{e064}';
pub const SETTINGS: char = '\u{e157}';
pub const VIDEO_OFF: char = '\u{e1a5}';
pub const GRID: char = '\u{e0ec}';
pub const MIRROR: char = '\u{e361}';
pub const FULL_SCREEN: char = '\u{e115}';
pub const LEAVE_FULL_SCREEN: char = '\u{e11d}';
pub const HIDE_VIDEO: char = '\u{e436}';
pub const SHOW_VIDEO: char = '\u{e438}';
pub const LESS: char = '\u{e11f}';
pub const MORE: char = '\u{e140}';
pub const CLOSE: char = '\u{e1b1}';
pub const RENAME: char = '\u{e1f8}';
pub const DELETE: char = '\u{e18d}';

const FONT: &str = "icons";

/// Makes the icons available in ordinary text, as characters of their own.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let tweak = FontTweak {
        // The glyphs fill their box, which sits lower than the letters beside it.
        y_offset_factor: 0.08,
        ..Default::default()
    };
    let data = FontData::from_static(include_bytes!("../assets/icons/lucide-subset.ttf")).tweak(tweak);
    fonts.font_data.insert(FONT.to_owned(), data.into());

    // Right after the text font: the codes are private ones, which the emoji
    // fonts that follow also use for pictures of their own.
    let family = fonts.families.entry(FontFamily::Proportional).or_default();
    family.insert(family.len().min(1), FONT.to_owned());
    ctx.set_fonts(fonts);
}
