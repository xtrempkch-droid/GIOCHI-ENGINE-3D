//! Panel rotation for consoles whose screen is mounted turned.
//!
//! Some handhelds have a **portrait** panel that the user reads landscape — the Powkiddy
//! x55 is the measured case (720×1280 DSI panel, `fbcon=rotate:3`). The kernel option turns
//! the *console text*, not an application's output, so a KMS/GBM app that draws an upright
//! image into a 720×1280 buffer appears rotated on the physical screen unless something
//! turns the present.
//!
//! # Who turns the picture: not this module, since the image of 2026-12-05
//!
//! `libSDL2` itself turns it. The `GIOCHI-SYSTEM` image carries
//! `buildroot-external/patches/sdl2/0001-kmsdrm-rotacao-do-painel.patch` (commit `b4f2244`),
//! which reads the DRM connector's `panel orientation` property and presents the frame
//! rotated inside `SwapWindow`. On that image an application that draws upright is
//! **correct**, and the delivered mode is landscape (1280×720 on a 720×1280 panel).
//!
//! So the module is **diagnostic**, not a transformation to apply:
//!
//! * [`panel_rotation`] says what the panel declares — it is how a patched image is
//!   distinguished from an unpatched one;
//! * [`RotationReport::decide`] turns that plus the **delivered mode** into the one of two
//!   facts worth logging, because the delivered mode is what tells them apart: portrait
//!   means nobody turned the present, landscape means the toolkit did.
//!
//! An earlier version of `platform/sdl.rs` warned unconditionally, which on a patched image
//! printed `the picture will be turned` while the picture was upright — an alarm pointing
//! at a defect that does not exist (issue #26, measured on the x55 on 2026-12-13).
//!
//! [`apply_to_size`](PanelRotation::apply_to_size) stays for a consumer that does have to
//! rotate its own output — an image without the SDL2 patch, or a renderer that presents
//! through KMS directly instead of through `SwapWindow`.
//!
//! ```no_run
//! use giochi_engine::platform::{panel_rotation, PanelRotation};
//!
//! let rotation = panel_rotation();
//! if rotation != PanelRotation::None {
//!     // Only for a presenter that does *not* already rotate: the delivered mode says.
//!     let (width, height) = rotation.apply_to_size((1280, 720));
//!     let _ = (width, height);
//! }
//! ```

use std::fmt;
use std::path::Path;

/// Where the kernel exposes the console rotation, `0`–`3`.
///
/// The same path the GIOCHI-OS launcher reads (`/sys/class/graphics/fbcon/rotate`).
pub const FBCON_ROTATE_PATH: &str = "/sys/class/graphics/fbcon/rotate";

/// How much the application must turn its own output so the picture is upright.
///
/// The kernel's `fbcon=rotate:N` turns the console by `N` quarter turns; an application
/// that ignores it therefore has to undo the same amount. The mapping is by measurement,
/// not by guesswork: the x55 reports `3` and the launcher's note says its apps need a
/// **counter-clockwise** quarter turn, which is `270` clockwise — [`Self::QuarterTurnCcw`].
///
/// # C ABI
///
/// Not exposed. A C consumer reads it through the Rust facade or repeats the one-line
/// sysfs read; no `giochi_*` symbol is added in this pass.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PanelRotation {
    /// No rotation: the ordinary case, and what every desktop reports.
    #[default]
    None = 0,
    /// Turn the drawing 90° clockwise.
    QuarterTurnCw = 1,
    /// Turn the drawing 180°.
    HalfTurn = 2,
    /// Turn the drawing 90° counter-clockwise (the x55 case, `fbcon=rotate:3`).
    QuarterTurnCcw = 3,
}

impl PanelRotation {
    /// Maps the value read from `/sys/class/graphics/fbcon/rotate` to the rotation an
    /// application must apply.
    ///
    /// `None` (file absent, unreadable) and out-of-range values both mean
    /// [`Self::None`]: the safe default is an unrotated picture, because a wrong rotation
    /// is worse than a missing one — a desktop without that sysfs file is every
    /// development machine.
    pub const fn from_fbcon(value: Option<u8>) -> Self {
        match value {
            Some(1) => Self::QuarterTurnCw,
            Some(2) => Self::HalfTurn,
            Some(3) => Self::QuarterTurnCcw,
            _ => Self::None,
        }
    }

    /// `true` when the width and height of a target have to be swapped.
    pub const fn swaps_dimensions(self) -> bool {
        matches!(self, Self::QuarterTurnCw | Self::QuarterTurnCcw)
    }

    /// `true` for the no-op rotation, so callers can skip an entire pass.
    pub const fn is_identity(self) -> bool {
        matches!(self, Self::None)
    }

    /// The size of the buffer an application must render into before turning it.
    ///
    /// For a quarter turn the panel is `panel_width`×`panel_height` but the drawing is
    /// the other way round, which is what makes a 720×1280 panel usable as a 1280×720
    /// landscape screen.
    pub const fn apply_to_size(self, panel_size: (u32, u32)) -> (u32, u32) {
        let (width, height) = panel_size;
        if self.swaps_dimensions() {
            (height, width)
        } else {
            (width, height)
        }
    }
}

impl fmt::Display for PanelRotation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::None => "none",
            Self::QuarterTurnCw => "90° clockwise",
            Self::HalfTurn => "180°",
            Self::QuarterTurnCcw => "90° counter-clockwise",
        };
        f.write_str(text)
    }
}

/// What the engine should say at startup about a panel that declares a rotation.
///
/// The decision uses two facts, and the second is what makes it honest: the angle alone
/// says a rotation exists, but only the **delivered mode** says whether anybody acted on
/// it. Measured on the x55 (2026-12-13) on an image with the SDL2 KMSDRM rotation patch:
/// the panel reports `fbcon=rotate:3` *and* the toolkit delivers `1280x720`, so the engine
/// drawing upright is correct.
///
/// # C ABI
///
/// Not exposed. It shares `PanelRotation`'s `#[repr(C)]` so the R1 rule in
/// `tests/c_shape.rs` holds without an exception entry — a diagnostic enum is still a
/// public type, and keeping it C-shaped is cheaper than justifying an exception.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationReport {
    /// The panel declares no rotation: nothing to say.
    None,
    /// The panel declares a rotation and the delivered mode is landscape, so the toolkit
    /// turned the present. The engine drawing upright is the correct behaviour.
    HandledByToolkit,
    /// The panel declares a rotation and the delivered mode is still portrait: nothing
    /// turned the present, so the picture will appear turned.
    Turned,
    /// A rotation is declared and the delivered mode could not be read, so neither claim
    /// can be made. Kept separate from [`Self::Turned`] deliberately: a warning that sends
    /// someone hunting for a defect must be based on a measurement, which is the whole
    /// point of issue #26.
    Unknown,
}

impl RotationReport {
    /// Decides from the declared rotation and the size of the mode the toolkit delivered.
    ///
    /// `delivered_mode` is `None` when the display mode could not be queried.
    pub fn decide(rotation: PanelRotation, delivered_mode: Option<(u32, u32)>) -> Self {
        if rotation.is_identity() {
            return Self::None;
        }
        match delivered_mode {
            Some((width, height)) if width > height => Self::HandledByToolkit,
            Some(_) => Self::Turned,
            None => Self::Unknown,
        }
    }
}

/// The rotation the current panel needs, read from the kernel.
///
/// Returns [`PanelRotation::None`] on any desktop or console whose panel is mounted the
/// right way up. Never panics and never fails: a missing file is the normal case, not an
/// error.
pub fn panel_rotation() -> PanelRotation {
    panel_rotation_from_path(Path::new(FBCON_ROTATE_PATH))
}

/// [`panel_rotation`] with the file named, so the reader is testable without sysfs.
pub fn panel_rotation_from_path(path: &Path) -> PanelRotation {
    PanelRotation::from_fbcon(fbcon_rotate_value_from_path(path))
}

/// The raw `fbcon` value, for diagnostics and logs.
///
/// `None` when the file is absent or does not hold a number. Kept separate from
/// [`panel_rotation`] so a caller can distinguish "reports 0" from "does not report".
pub fn fbcon_rotate_value() -> Option<u8> {
    fbcon_rotate_value_from_path(Path::new(FBCON_ROTATE_PATH))
}

/// [`fbcon_rotate_value`] with the file named.
pub fn fbcon_rotate_value_from_path(path: &Path) -> Option<u8> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse::<u8>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_file(contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "giochi-fbcon-rotate-{}-{:?}.txt",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut file = std::fs::File::create(&path).expect("create temp file");
        file.write_all(contents.as_bytes())
            .expect("write temp file");
        path
    }

    #[test]
    fn zero_and_absent_mean_no_rotation() {
        assert_eq!(PanelRotation::from_fbcon(Some(0)), PanelRotation::None);
        assert_eq!(PanelRotation::from_fbcon(None), PanelRotation::None);
    }

    #[test]
    fn the_x55_value_three_is_a_counter_clockwise_quarter_turn() {
        assert_eq!(
            PanelRotation::from_fbcon(Some(3)),
            PanelRotation::QuarterTurnCcw
        );
    }

    #[test]
    fn one_and_two_are_the_clockwise_quarter_turn_and_the_half_turn() {
        assert_eq!(
            PanelRotation::from_fbcon(Some(1)),
            PanelRotation::QuarterTurnCw
        );
        assert_eq!(PanelRotation::from_fbcon(Some(2)), PanelRotation::HalfTurn);
    }

    #[test]
    fn out_of_range_values_fall_back_to_no_rotation() {
        for value in [4, 5, 42, u8::MAX] {
            assert_eq!(PanelRotation::from_fbcon(Some(value)), PanelRotation::None);
        }
    }

    #[test]
    fn a_quarter_turn_swaps_the_drawing_size() {
        let portrait = (720, 1280);
        assert_eq!(
            PanelRotation::QuarterTurnCcw.apply_to_size(portrait),
            (1280, 720)
        );
        assert_eq!(
            PanelRotation::QuarterTurnCw.apply_to_size(portrait),
            (1280, 720)
        );
        assert_eq!(PanelRotation::HalfTurn.apply_to_size(portrait), portrait);
        assert_eq!(PanelRotation::None.apply_to_size(portrait), portrait);
    }

    #[test]
    fn only_the_quarter_turns_swap_dimensions() {
        assert!(PanelRotation::QuarterTurnCw.swaps_dimensions());
        assert!(PanelRotation::QuarterTurnCcw.swaps_dimensions());
        assert!(!PanelRotation::HalfTurn.swaps_dimensions());
        assert!(!PanelRotation::None.swaps_dimensions());
    }

    #[test]
    fn identity_is_only_none() {
        assert!(PanelRotation::None.is_identity());
        for rotation in [
            PanelRotation::QuarterTurnCw,
            PanelRotation::HalfTurn,
            PanelRotation::QuarterTurnCcw,
        ] {
            assert!(!rotation.is_identity());
        }
    }

    #[test]
    fn the_file_is_read_and_trimmed() {
        let path = temp_file("3\n");
        assert_eq!(
            panel_rotation_from_path(&path),
            PanelRotation::QuarterTurnCcw
        );
        assert_eq!(fbcon_rotate_value_from_path(&path), Some(3));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_missing_file_is_no_rotation_rather_than_an_error() {
        let path = std::path::Path::new("/nonexistent/giochi/fbcon/rotate");
        assert_eq!(panel_rotation_from_path(path), PanelRotation::None);
        assert_eq!(fbcon_rotate_value_from_path(path), None);
    }

    #[test]
    fn text_that_is_not_a_number_is_no_rotation() {
        let path = temp_file("landscape\n");
        assert_eq!(panel_rotation_from_path(&path), PanelRotation::None);
        assert_eq!(fbcon_rotate_value_from_path(&path), None);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_rotated_panel_with_a_landscape_mode_was_handled_by_the_toolkit() {
        // The measured x55 case on the 2026-12-05 image: panel 720x1280, mode 1280x720.
        assert_eq!(
            RotationReport::decide(PanelRotation::QuarterTurnCcw, Some((1280, 720))),
            RotationReport::HandledByToolkit
        );
    }

    #[test]
    fn a_rotated_panel_with_a_portrait_mode_will_be_turned() {
        assert_eq!(
            RotationReport::decide(PanelRotation::QuarterTurnCcw, Some((720, 1280))),
            RotationReport::Turned
        );
    }

    #[test]
    fn an_unknown_mode_claims_neither() {
        // Issue #26: a warning that sends someone hunting for a defect must come from a
        // measurement. Without the mode there is no measurement.
        assert_eq!(
            RotationReport::decide(PanelRotation::HalfTurn, None),
            RotationReport::Unknown
        );
    }

    #[test]
    fn an_unrotated_panel_reports_nothing_whatever_the_mode() {
        for mode in [None, Some((1280, 720)), Some((720, 1280))] {
            assert_eq!(
                RotationReport::decide(PanelRotation::None, mode),
                RotationReport::None
            );
        }
    }

    #[test]
    fn a_square_mode_is_not_treated_as_landscape() {
        assert_eq!(
            RotationReport::decide(PanelRotation::QuarterTurnCw, Some((640, 640))),
            RotationReport::Turned
        );
    }

    #[test]
    fn display_mentions_the_angle() {
        assert_eq!(PanelRotation::None.to_string(), "none");
        assert!(PanelRotation::QuarterTurnCcw
            .to_string()
            .contains("counter"));
    }
}
