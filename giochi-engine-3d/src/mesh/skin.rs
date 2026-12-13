//! Skeletal skinning: up to 32 bone matrices, four influences per vertex.
//!
//! # Why 32 bones
//!
//! The limit is a vertex-uniform budget, measured on the device this engine targets. The
//! R35S reports `MAX_VERTEX_UNIFORM_VECTORS = 4088` (Mali-G31/Panfrost); one `mat4` is four
//! vectors, so 32 bone matrices cost **128** of them. The rest of the vertex stage uses
//! well under a hundred. The number is conservative on purpose: 64 bones would still fit
//! on that device, but not on a GLES 2.0 implementation that reports the spec's minimum of
//! 128 vectors, which this engine must not fail to compile on.
//!
//! # Why a separate buffer
//!
//! [`SkinVertex`] lives in its own VBO instead of growing [`Vertex`](super::Vertex). A
//! static mesh — most of them — pays nothing: the skin buffer is `None`, attributes 7 and
//! 8 stay disabled, and the vertex stride stays 32 bytes. Growing `Vertex` would have
//! added 8 bytes to every vertex in every scene to serve the minority that animate.
//!
//! # Zero weights mean "not skinned"
//!
//! `weights == [0, 0, 0, 0]` must render exactly as the mesh would without skinning. That
//! is not a convenience: every consumer written before ABI v8 passes zeroed skin data, and
//! a shader that treated it as real weights would collapse those meshes onto the origin.
//! The rule is enforced in `skinned.vert` and covered by a test here.

use bytemuck::{Pod, Zeroable};

/// Bone matrices a mesh may bind. See the module documentation for where 32 comes from.
pub const MAX_BONES: usize = 32;

/// Influences per vertex. GLES 2.0 caps attributes at 16 slots; one `u8x4` pair is cheap.
pub const INFLUENCES: usize = 4;

/// The per-vertex skin data, uploaded to its own buffer.
///
/// Eight bytes: four joint indices and four weights, both `u8`. The weights are normalised
/// by the GPU (`GL_UNSIGNED_BYTE` with `normalized = true`), so `255` is a weight of 1.0 —
/// which is why [`Self::from_f32`] does the rounding instead of leaving it to the caller.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct SkinVertex {
    /// Bone indices, one per influence. Values at or above [`MAX_BONES`] are clamped by
    /// the shader, not here: a `u8` cannot represent "invalid" without spending a bit.
    pub joints: [u8; INFLUENCES],
    /// Influence weights in `0..=255`, normalised to `0.0..=1.0` by the GPU.
    pub weights: [u8; INFLUENCES],
}

impl SkinVertex {
    /// The value that means "this vertex is not skinned".
    pub const RIGID: Self = Self {
        joints: [0; INFLUENCES],
        weights: [0; INFLUENCES],
    };

    /// Builds from float weights, which is what a loader has.
    ///
    /// Each weight is clamped to `0.0..=1.0` and rounded to the nearest `u8`. The four are
    /// **not** renormalised here: a glTF exporter already normalises them, and silently
    /// rewriting a file's weights would hide a broken export instead of showing it.
    pub fn from_f32(joints: [u8; INFLUENCES], weights: [f32; INFLUENCES]) -> Self {
        let mut bytes = [0u8; INFLUENCES];
        for (slot, weight) in bytes.iter_mut().zip(weights) {
            *slot = if weight.is_finite() {
                (weight.clamp(0.0, 1.0) * 255.0).round() as u8
            } else {
                0
            };
        }
        Self {
            joints,
            weights: bytes,
        }
    }

    /// `true` when no influence has any weight: the vertex renders rigid.
    pub fn is_rigid(&self) -> bool {
        self.weights.iter().all(|weight| *weight == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_struct_is_the_documented_eight_bytes() {
        assert_eq!(core::mem::size_of::<SkinVertex>(), 8);
        assert_eq!(core::mem::align_of::<SkinVertex>(), 1);
    }

    #[test]
    fn zeroed_data_is_rigid_and_that_is_the_default() {
        assert_eq!(SkinVertex::default(), SkinVertex::RIGID);
        assert!(SkinVertex::default().is_rigid());
    }

    #[test]
    fn float_weights_round_to_the_nearest_byte() {
        let skin = SkinVertex::from_f32([1, 2, 3, 4], [0.0, 0.5, 1.0, 0.25]);
        assert_eq!(skin.joints, [1, 2, 3, 4]);
        assert_eq!(skin.weights[0], 0);
        assert_eq!(skin.weights[1], 128); // 0.5 * 255 = 127.5 -> 128
        assert_eq!(skin.weights[2], 255);
        assert_eq!(skin.weights[3], 64); // 0.25 * 255 = 63.75 -> 64
        assert!(!skin.is_rigid());
    }

    #[test]
    fn out_of_range_and_non_finite_weights_are_clamped_not_wrapped() {
        let skin = SkinVertex::from_f32([0; 4], [-1.0, 4.0, f32::NAN, f32::INFINITY]);
        assert_eq!(skin.weights, [0, 255, 0, 0]);
    }

    #[test]
    fn a_single_full_influence_is_not_rigid() {
        let skin = SkinVertex::from_f32([7, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
        assert!(!skin.is_rigid());
        assert_eq!(skin.joints[0], 7);
        assert_eq!(skin.weights[0], 255);
    }
}
