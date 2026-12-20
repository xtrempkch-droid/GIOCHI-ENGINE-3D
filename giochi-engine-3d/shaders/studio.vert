#version 100
// Studio vertex shader for GLES 2.0.
//
// Same world-space pipeline as phong.vert and textured.vert: the fragment shader
// lights in world space, so the backdrop, softboxes and reflections stay put when the
// camera orbits. The UV is passed through for the optional texture of the material.
precision highp float;

uniform mat4 u_view_proj;
uniform mat4 u_model;
uniform mat4 u_normal_matrix;

attribute vec3 a_position;
attribute vec3 a_normal;
attribute vec2 a_uv;

varying vec2 v_uv;
varying vec3 v_world_normal;
varying vec3 v_world_position;

void main() {
    vec4 world = u_model * vec4(a_position, 1.0);
    v_uv = a_uv;
    v_world_position = world.xyz;
    v_world_normal = mat3(u_normal_matrix) * a_normal;
    gl_Position = u_view_proj * world;
}
