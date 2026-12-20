#version 100
// Textured vertex shader for GLES 2.0.
//
// Same world-space pipeline as phong.vert: the fragment shader lights in world space,
// so a non-uniformly scaled object shades as the shape it is, not as `mat3(u_model)`
// would make it (that matrix only agrees with the inverse-transpose under uniform
// scale).
precision highp float;

uniform mat4 u_view_proj;
uniform mat4 u_model;
uniform mat4 u_normal_matrix;

attribute vec3 a_position;
attribute vec3 a_normal;
attribute vec2 a_uv;

varying vec2 v_uv;
varying vec3 v_world_normal;
// Fog distance is measured in world space; see flat.vert.
varying vec3 v_world_position;

void main() {
    vec4 world = u_model * vec4(a_position, 1.0);
    v_uv = a_uv;
    v_world_position = world.xyz;
    v_world_normal = mat3(u_normal_matrix) * a_normal;
    gl_Position = u_view_proj * world;
}
