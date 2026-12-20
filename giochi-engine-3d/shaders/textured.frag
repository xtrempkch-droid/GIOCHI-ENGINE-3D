#version 100
// Textured fragment shader for GLES 2.0.
//
// The same directional Phong-lite term as phong.frag, with the sampled texture standing
// in for the flat `u_color`. A textured surface therefore gets the same highlight the
// material asks for — the difference between a fabric that reads as a picture and one
// that reads as fabric is the specular.
precision mediump float;

uniform sampler2D u_texture;
uniform vec4 u_tint;
uniform vec3 u_light_direction;
uniform vec3 u_light_color;
uniform float u_ambient_strength;
uniform float u_specular_strength;
uniform float u_shininess;
uniform vec3 u_camera_position;
// PBR-lite (ADR-074): the two numbers a metallic-roughness material owns that a
// Blinn-Phong term can express.
uniform vec3 u_emissive;
uniform float u_metallic;
// Fog (docs/3D.md §5.1). Disabled costs one multiply by zero.
uniform vec3 u_fog_color;
uniform float u_fog_start;
uniform float u_fog_end;
uniform float u_fog_density;
uniform float u_fog_enabled;

varying vec2 v_uv;
varying vec3 v_world_normal;
varying vec3 v_world_position;

float fog_factor() {
    if (u_fog_enabled < 0.5) {
        return 0.0;
    }
    float distance = length(v_world_position - u_camera_position);
    if (u_fog_density > 0.0) {
        float scaled = u_fog_density * distance;
        return clamp(1.0 - exp(-scaled * scaled), 0.0, 1.0);
    }
    float range = max(u_fog_end - u_fog_start, 0.0001);
    return clamp((distance - u_fog_start) / range, 0.0, 1.0);
}

void main() {
    vec4 sample_color = texture2D(u_texture, v_uv);
    vec4 color = sample_color * u_tint;

    vec3 normal = normalize(v_world_normal);

    // `u_light_direction` points the way the light travels, so the vector towards the
    // light is its negation (see phong.frag).
    vec3 to_light = normalize(-u_light_direction);
    vec3 to_eye = normalize(u_camera_position - v_world_position);

    float diffuse = max(dot(normal, to_light), 0.0);

    vec3 half_vector = normalize(to_light + to_eye);
    float specular = 0.0;
    if (diffuse > 0.0) {
        specular = pow(max(dot(normal, half_vector), 0.0), u_shininess);
    }

    float metallic = clamp(u_metallic, 0.0, 1.0);
    vec3 surface = color.rgb * (1.0 - metallic);
    vec3 tint = mix(vec3(1.0), color.rgb, metallic);

    vec3 ambient = color.rgb * u_ambient_strength;
    vec3 direct = surface * u_light_color * diffuse;
    vec3 highlight = tint * u_light_color * specular * u_specular_strength;

    vec3 lit = ambient + direct + highlight + u_emissive;
    gl_FragColor = vec4(mix(lit, u_fog_color, fog_factor()), color.a);
}
