//! The size of the window, remembered from one run to the next.
//!
//! It has a file of its own: only the window writes it, and often, while the
//! settings are shared with the tray process.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{settings, theme};

/// The rail and the panel, without the video.
const COMPACT_WIDTH: f32 = theme::RAIL_WIDTH + theme::PANEL_WIDTH;
pub const MIN_SIZE: [f32; 2] = [COMPACT_WIDTH, 420.0];
const MAX_SIZE: f32 = 10_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Geometry {
    pub height: f32,
    /// The width without the video area.
    pub width: f32,
    /// The width with the video area.
    #[serde(alias = "preview_width")]
    pub wide_width: f32,
    /// Whether the camera was sending video.
    pub preview: bool,
    /// Whether the video area was hidden.
    pub compact: bool,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            height: 740.0,
            width: COMPACT_WIDTH,
            wide_width: COMPACT_WIDTH + theme::VIDEO_WIDTH,
            preview: false,
            compact: false,
        }
    }
}

impl Geometry {
    /// The window size with or without the video area.
    pub fn size(&self) -> [f32; 2] {
        let width = if self.compact { self.width } else { self.wide_width };
        [width, self.height]
    }

    /// Replaces values no window could have, such as those of a damaged file.
    fn checked(self) -> Self {
        let fallback = Self::default();
        let within = |value: f32, min: f32, fallback: f32| {
            if value.is_finite() && (min..=MAX_SIZE).contains(&value) {
                value
            } else {
                fallback
            }
        };
        Self {
            height: within(self.height, MIN_SIZE[1], fallback.height),
            width: within(self.width, MIN_SIZE[0], fallback.width),
            wide_width: within(
                self.wide_width,
                MIN_SIZE[0] + theme::MIN_VIDEO_WIDTH,
                fallback.wide_width,
            ),
            // Without its area the video is off.
            preview: self.preview && !self.compact,
            compact: self.compact,
        }
    }
}

fn file() -> PathBuf {
    settings::directory().join("window.json")
}

/// Reads the remembered size; a missing or damaged file gives the defaults.
pub fn load() -> Geometry {
    fs::read_to_string(file())
        .ok()
        .and_then(|text| serde_json::from_str::<Geometry>(&text).ok())
        .unwrap_or_default()
        .checked()
}

pub fn save(geometry: &Geometry) -> Result<(), String> {
    let failed = |error| format!("Cannot remember the window size: {error}");
    fs::create_dir_all(settings::directory()).map_err(failed)?;
    let text = serde_json::to_string_pretty(geometry).map_err(|error| error.to_string())?;
    let temporary = settings::directory().join(".window.tmp");
    fs::write(&temporary, text + "\n").map_err(failed)?;
    fs::rename(&temporary, file()).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_width_for_the_video() {
        let mut geometry = Geometry {
            height: 700.0,
            width: 500.0,
            wide_width: 1400.0,
            preview: false,
            compact: true,
        };
        assert_eq!(geometry.size(), [500.0, 700.0]);
        geometry.compact = false;
        assert_eq!(geometry.size(), [1400.0, 700.0]);
    }

    #[test]
    fn replaces_impossible_sizes() {
        let damaged: Geometry =
            serde_json::from_str(r#"{"height":-5,"width":1e9,"wide_width":100,"preview":true}"#).unwrap();
        let expected = Geometry {
            preview: true,
            ..Geometry::default()
        };
        assert_eq!(damaged.checked(), expected);

        let partial: Geometry = serde_json::from_str(r#"{"height":900}"#).unwrap();
        assert_eq!(partial.checked().height, 900.0);
        assert_eq!(partial.checked().width, COMPACT_WIDTH);
    }

    #[test]
    fn reads_the_file_of_an_older_version() {
        let old: Geometry =
            serde_json::from_str(r#"{"height":760,"width":440,"preview_width":1300,"preview":true}"#)
                .unwrap();
        let geometry = old.checked();
        assert_eq!(geometry.size(), [1300.0, 760.0]);
        assert!(geometry.preview && !geometry.compact);
    }

    #[test]
    fn keeps_the_camera_off_without_the_video_area() {
        let hidden: Geometry = serde_json::from_str(r#"{"preview":true,"compact":true}"#).unwrap();
        assert!(!hidden.checked().preview);
    }
}
