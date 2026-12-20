//! Snapping: rounding a drag's result to the grid, the angle step or the scale step.
//!
//! The drag itself stays continuous — dragging with snap on still follows the pointer, and
//! the *result* is rounded before it is written to the scene. That is what makes releasing
//! Ctrl mid-drag leave the object where the snapped frame put it instead of jumping: the
//! snap is a property of the transform the drag produced, not an accumulator.
//!
//! Translation snaps absolute positions to half-metre steps (a floor grid), rotation snaps
//! Euler angles to 15° (the 24 positions a clock face suggests), and scale snaps to tenths.
//! Those are the steps Godot and Blender use by default; the numbers are constants here so
//! the drag and any future preference edit agree.

use giochi_engine_3d::scene::NodeTransform;

use crate::panels::inspector::{euler_degrees_to_quat, quat_to_euler_degrees};

/// Grid step for translation, in world units.
pub const TRANSLATE_STEP: f32 = 0.5;
/// Angle step for rotation, in degrees.
pub const ROTATE_STEP_DEGREES: f32 = 15.0;
/// Step for scale factors.
pub const SCALE_STEP: f32 = 0.1;

/// Snaps a translated transform's position to the grid.
pub fn snap_translation(transform: NodeTransform) -> NodeTransform {
    NodeTransform {
        position: [
            round_to(transform.position[0], TRANSLATE_STEP),
            round_to(transform.position[1], TRANSLATE_STEP),
            round_to(transform.position[2], TRANSLATE_STEP),
        ],
        ..transform
    }
}

/// Snaps a rotated transform's Euler angles to [`ROTATE_STEP_DEGREES`].
pub fn snap_rotation(transform: NodeTransform) -> NodeTransform {
    let euler = quat_to_euler_degrees(transform.rotation);
    let snapped = [
        round_to(euler[0], ROTATE_STEP_DEGREES),
        round_to(euler[1], ROTATE_STEP_DEGREES),
        round_to(euler[2], ROTATE_STEP_DEGREES),
    ];
    NodeTransform {
        rotation: euler_degrees_to_quat(snapped),
        ..transform
    }
}

/// Snaps a scaled transform to [`SCALE_STEP`].
///
/// A factor that rounds to zero is clamped to one step on the side the drag was on: a zero
/// scale makes the object invisible and impossible to grab back.
pub fn snap_scale(transform: NodeTransform) -> NodeTransform {
    NodeTransform {
        scale: [
            snap_scale_factor(transform.scale[0]),
            snap_scale_factor(transform.scale[1]),
            snap_scale_factor(transform.scale[2]),
        ],
        ..transform
    }
}

fn snap_scale_factor(value: f32) -> f32 {
    if !value.is_finite() {
        return value;
    }
    let snapped = round_to(value, SCALE_STEP);
    if snapped.abs() < SCALE_STEP * 0.5 {
        if value < 0.0 {
            -SCALE_STEP
        } else {
            SCALE_STEP
        }
    } else {
        snapped
    }
}

fn round_to(value: f32, step: f32) -> f32 {
    if !value.is_finite() {
        return value;
    }
    (value / step).round() * step
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform() -> NodeTransform {
        NodeTransform::default()
    }

    #[test]
    fn translation_snaps_to_the_nearest_half_unit() {
        let snapped = snap_translation(NodeTransform {
            position: [0.74, -0.26, 1.3],
            ..transform()
        });
        assert_eq!(snapped.position, [0.5, -0.5, 1.5]);
    }

    #[test]
    fn rotation_snaps_to_fifteen_degree_steps() {
        let snapped = snap_rotation(NodeTransform {
            rotation: euler_degrees_to_quat([0.0, 20.0, 0.0]),
            ..transform()
        });
        let expected = glam::Quat::from_array(euler_degrees_to_quat([0.0, 15.0, 0.0]));
        let actual = glam::Quat::from_array(snapped.rotation);
        assert!(
            actual.dot(expected).abs() > 0.9999,
            "20° should snap to 15°, got {actual:?}"
        );
    }

    #[test]
    fn scale_snaps_to_tenths_and_never_collapses_to_zero() {
        let snapped = snap_scale(NodeTransform {
            scale: [1.24, 0.04, -0.02],
            ..transform()
        });
        assert!((snapped.scale[0] - 1.2).abs() < 1e-5, "{:?}", snapped.scale);
        assert_eq!(snapped.scale[1], SCALE_STEP);
        assert_eq!(snapped.scale[2], -SCALE_STEP);
    }

    #[test]
    fn snapping_one_channel_leaves_the_others_alone() {
        let start = NodeTransform {
            position: [0.3, 0.3, 0.3],
            rotation: euler_degrees_to_quat([10.0, 20.0, 30.0]),
            scale: [1.3, 1.3, 1.3],
        };
        assert_eq!(snap_translation(start).rotation, start.rotation);
        assert_eq!(snap_translation(start).scale, start.scale);
        assert_eq!(snap_rotation(start).position, start.position);
        assert_eq!(snap_scale(start).position, start.position);
    }
}
