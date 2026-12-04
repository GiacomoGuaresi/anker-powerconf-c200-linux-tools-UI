//! How the camera controls are named, grouped and worded in the window.

use crate::backend::{Choice, Control, ControlType};
use crate::icons;

/// Controls shown together, under a title when they need one.
pub struct Group {
    pub title: Option<&'static str>,
    pub controls: &'static [&'static str],
}

/// What the window shows at a time: one entry of the rail.
pub struct Page {
    pub title: &'static str,
    pub icon: char,
    pub groups: &'static [Group],
}

impl Page {
    /// Whether the camera control `name` is set on this page.
    pub fn holds(&self, name: &str) -> bool {
        // The pad stands for the two controls it moves.
        let shown_as = match name {
            "pan_absolute" | "tilt_absolute" => "pan_tilt",
            name => name,
        };
        self.groups.iter().any(|group| group.controls.contains(&shown_as))
    }
}

pub const PAGES: &[Page] = &[
    Page {
        title: "Framing",
        icon: icons::FRAMING,
        groups: &[
            Group {
                title: None,
                controls: &["fov", "zoom_absolute", "pan_tilt"],
            },
            Group {
                title: Some("Orientation"),
                controls: &["horizontal_flip", "vertical_screen"],
            },
            Group {
                title: Some("Focus"),
                controls: &["focus_automatic_continuous", "focus_absolute"],
            },
        ],
    },
    Page {
        title: "Image",
        icon: icons::IMAGE,
        groups: &[
            Group {
                title: None,
                controls: &["brightness", "contrast", "saturation", "sharpness"],
            },
            Group {
                title: Some("Dynamic range"),
                controls: &["hdr"],
            },
        ],
    },
    Page {
        title: "Light",
        icon: icons::LIGHT,
        groups: &[
            Group {
                title: Some("Exposure"),
                controls: &["auto_exposure", "exposure_time_absolute"],
            },
            Group {
                title: Some("White balance"),
                controls: &["white_balance_automatic", "white_balance_temperature"],
            },
            Group {
                title: Some("Flicker"),
                controls: &["power_line_frequency", "anti_flicker"],
            },
        ],
    },
];

pub fn label(name: &str) -> &str {
    match name {
        "fov" => "Field of view",
        "zoom_absolute" => "Zoom",
        "pan_tilt" => "Pan / Tilt",
        "pan_absolute" => "Pan",
        "tilt_absolute" => "Tilt",
        "horizontal_flip" => "Mirror",
        "vertical_screen" => "Portrait mode",
        "brightness" => "Brightness",
        "contrast" => "Contrast",
        "saturation" => "Saturation",
        "sharpness" => "Sharpness",
        "hdr" => "HDR",
        "auto_exposure" => "Manual exposure",
        "exposure_time_absolute" => "Exposure time",
        "white_balance_automatic" => "Auto white balance",
        "white_balance_temperature" => "Temperature",
        "focus_automatic_continuous" => "Autofocus",
        "focus_absolute" => "Focus distance",
        "power_line_frequency" => "Power line",
        "anti_flicker" => "Anti-flicker",
        other => other,
    }
}

/// How a number is shown: the factor from the camera's unit, the decimals
/// worth showing and the unit itself.
fn unit(name: &str) -> (f64, usize, &'static str) {
    match name {
        "white_balance_temperature" => (1.0, 0, " K"),
        // The camera counts in tenths of a millisecond.
        "exposure_time_absolute" => (0.1, 1, " ms"),
        // 100 is no zoom.
        "zoom_absolute" => (0.01, 2, "×"),
        _ => (1.0, 0, ""),
    }
}

/// How far a press of − or + moves a numeric control: a change worth seeing,
/// in whole steps of the camera.
pub fn nudge(name: &str, step: i32) -> i32 {
    let step = step.max(1);
    let wanted = match name {
        // A tenth of the zoom factor.
        "zoom_absolute" => 10,
        "white_balance_temperature" => 100,
        _ => 1,
    };
    // Rounded up to whole steps.
    (wanted + step - 1) / step * step
}

/// A value of a numeric control with its unit, such as `4500 K`.
pub fn format_value(name: &str, value: i32) -> String {
    let (factor, decimals, suffix) = unit(name);
    format!("{:.decimals$}{suffix}", f64::from(value) * factor)
}

/// Reads back what `format_value` writes, with or without the unit.
pub fn parse_value(name: &str, text: &str) -> Option<f64> {
    let (factor, _, _) = unit(name);
    let number = text
        .trim()
        .trim_end_matches(|character: char| !character.is_ascii_digit())
        .replace(',', ".");
    number.parse::<f64>().ok().map(|value| (value / factor).round())
}

pub fn capitalised(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

/// The text for one of the choices of a control.
pub fn choice_label(name: &str, choice: &Choice) -> String {
    match name {
        "fov" => format!("{} {}°", capitalised(&choice.label), choice.value),
        _ => capitalised(&choice.label),
    }
}

/// A value of any control in words, for hints and summaries.
pub fn describe(control: &Control, value: i32) -> String {
    match control.kind {
        ControlType::Bool => if value != 0 { "on" } else { "off" }.to_owned(),
        ControlType::Int => format_value(&control.name, value),
        ControlType::Choice => control
            .choices
            .iter()
            .find(|choice| choice.value == value)
            .map_or_else(|| value.to_string(), |choice| choice_label(&control.name, choice)),
    }
}

/// Why a manual control is greyed out.
pub fn inactive_hint(name: &str) -> &'static str {
    match name {
        "white_balance_temperature" => "Turn off Auto white balance to set the temperature",
        "focus_absolute" => "Turn off Autofocus to set the focus distance",
        "exposure_time_absolute" => "Turn on Manual exposure to set the exposure time",
        _ => "Not adjustable right now",
    }
}

/// Manual controls that cannot be written while their automatic mode is on,
/// which is the factory default.
pub fn is_manual_only(name: &str) -> bool {
    matches!(
        name,
        "white_balance_temperature" | "focus_absolute" | "exposure_time_absolute"
    )
}

/// Controls whose value the camera does not report back: it answers with a
/// fixed or stale value, so the window keeps the last value it wrote.
pub fn is_write_only(name: &str) -> bool {
    matches!(name, "hdr" | "anti_flicker")
}

/// Controls the camera only changes while it is sending video.
pub fn needs_streaming(name: &str) -> bool {
    matches!(name, "hdr" | "horizontal_flip" | "anti_flicker")
}

/// Shown when the camera keeps its old value after a write.
pub fn not_applied_hint(name: &str) -> &'static str {
    match name {
        "horizontal_flip" => "Mirror only changes while the camera is in use by an application",
        _ => "The camera kept its previous value",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_values_with_their_unit() {
        assert_eq!(format_value("white_balance_temperature", 4500), "4500 K");
        assert_eq!(format_value("exposure_time_absolute", 156), "15.6 ms");
        assert_eq!(format_value("zoom_absolute", 175), "1.75×");
        assert_eq!(format_value("brightness", 50), "50");
    }

    #[test]
    fn nudges_by_whole_steps() {
        assert_eq!(nudge("brightness", 1), 1);
        assert_eq!(nudge("zoom_absolute", 1), 10);
        assert_eq!(nudge("white_balance_temperature", 10), 100);
        assert_eq!(nudge("white_balance_temperature", 30), 120);
        assert_eq!(nudge("focus_absolute", 5), 5);
        assert_eq!(nudge("brightness", 0), 1);
    }

    #[test]
    fn reads_values_back() {
        assert_eq!(parse_value("white_balance_temperature", "5000 K"), Some(5000.0));
        assert_eq!(parse_value("exposure_time_absolute", "15.6 ms"), Some(156.0));
        assert_eq!(parse_value("exposure_time_absolute", "20"), Some(200.0));
        assert_eq!(parse_value("zoom_absolute", "2,5×"), Some(250.0));
        assert_eq!(parse_value("brightness", " 42 "), Some(42.0));
        assert_eq!(parse_value("brightness", "many"), None);
    }

    #[test]
    fn every_control_is_on_one_page() {
        let mut seen = std::collections::HashSet::new();
        for control in PAGES
            .iter()
            .flat_map(|page| page.groups)
            .flat_map(|group| group.controls)
        {
            assert!(seen.insert(control), "{control} is shown twice");
            assert_ne!(label(control), *control, "{control} has no name");
        }
        assert!(PAGES[0].holds("pan_absolute"));
        assert!(PAGES[0].holds("zoom_absolute"));
        assert!(!PAGES[1].holds("tilt_absolute"));
    }

    #[test]
    fn names_the_choices() {
        let wide = Choice {
            value: 95,
            label: "wide".into(),
        };
        assert_eq!(choice_label("fov", &wide), "Wide 95°");
        assert_eq!(choice_label("power_line_frequency", &wide), "Wide");
    }
}
