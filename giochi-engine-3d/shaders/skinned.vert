#version 100
// Skinned vertex shader for GLES 2.0: up to 32 bones, four influences per vertex.
//
// The fragment stage is `phong.frag`, so a skinned character and a `Phong` cube lit by the
// same sun are shaded by the same code — the only difference is where the position and
// the normal came from.
//
// # Why the shape of the lookups
//
// GLSL ES 1.00 requires array indices to be "constant-index-expressions": a uniform array
// cannot be indexed by a value read from an attribute. `bone_matrix` therefore walks the
// array with a loop whose bounds are constants and selects the one that matches — the
// standard workaround, and the reason a bone index above 31 clamps to the identity
// instead of reading out of bounds (which would be undefined, not an error).
//
// # Zero weights mean "not skinned"
//
// Every consumer written before ABI v8 sends joints and weights of zero. `u_skinned` says
// whether the mesh has a skin buffer at all, and the weight sum guard covers a buffer that
// exists but leaves a vertex unweighted. Without both, a rigid mesh would collapse onto
// the origin — the failure this rule exists to prevent.
precision highp float;

uniform mat4 u_view_proj;
uniform mat4 u_model;
uniform mat4 u_normal_matrix;
uniform mat4 u_bones[32];
// 1.0 when the mesh being drawn carries skin data; 0.0 for a rigid mesh using this shader.
uniform float u_skinned;

attribute vec3 a_position;
attribute vec3 a_normal;
// Joint indices. The attribute is *not* normalised: the bytes are indices, 0..31.
attribute vec4 a_joints;
// Influence weights. Normalised by the GPU, so 255 arrives here as 1.0.
attribute vec4 a_weights;

varying vec3 v_world_normal;
varying vec3 v_world_position;

mat4 bone_matrix(float index) {
    mat4 result = mat4(1.0);
    for (int i = 0; i < 32; i++) {
        if (float(i) == index) {
            result = u_bones[i];
        }
    }
    return result;
}

void main() {
    mat4 skin = mat4(1.0);
    if (u_skinned > 0.5) {
        float total = a_weights.x + a_weights.y + a_weights.z + a_weights.w;
        if (total > 0.001) {
            skin = a_weights.x * bone_matrix(a_joints.x)
                 + a_weights.y * bone_matrix(a_joints.y)
                 + a_weights.z * bone_matrix(a_joints.z)
                 + a_weights.w * bone_matrix(a_joints.w);
        }
    }

    vec4 world = u_model * skin * vec4(a_position, 1.0);
    v_world_position = world.xyz;
    // The bone rotation applies to the normal as well; skipping it makes a rotating limb
    // shade as though it were still standing.
    v_world_normal = mat3(u_normal_matrix) * mat3(skin) * a_normal;
    gl_Position = u_view_proj * world;
}
