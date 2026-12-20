#version 100
// Studio fragment shader for GLES 2.0.
//
// Phong-lite plus the shading features a material showcase needs, kept inside what
// GLES 2.0 and a Mali GPU can afford:
//
//   - clearcoat: a second, much tighter specular lobe with its own IOR (Fresnel);
//   - transmission: a dielectric body whose colour comes from a refracted lookup in
//     the procedural studio environment — no render target is needed;
//   - anisotropy: the highlight is stretched along the surface tangent (brushed metal);
//   - studio environment: a gradient with two softboxes, sampled by the reflection
//     vector. The spec's "area softboxes or HDRI" is this function, not a texture.
//
// The base term is the same directional Phong-lite as phong.frag, so a material with
// every extension turned off shades as it does there.
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif

uniform vec4 u_color;
uniform sampler2D u_texture;
uniform float u_has_texture;
uniform vec3 u_light_direction;
uniform vec3 u_light_color;
uniform float u_ambient_strength;
uniform float u_specular_strength;
uniform float u_shininess;
uniform vec3 u_camera_position;
uniform vec3 u_emissive;
uniform float u_metallic;
uniform float u_clearcoat;
uniform float u_clearcoat_roughness;
uniform float u_clearcoat_ior;
uniform float u_transmission;
uniform float u_ior;
uniform float u_anisotropy;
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

// Fresnel reflectance at normal incidence: the same formula as
// `Shading::f0_from_ior` on the CPU side.
float f0_from_ior(float ior) {
    float r = (ior - 1.0) / (ior + 1.0);
    return r * r;
}

// The procedural studio: a vertical gradient (dark floor, mid horizon, bright ceiling)
// and two softboxes, one high on each side. `direction` is a reflection or refraction
// vector; the result is the environment colour seen along it.
vec3 studio_environment(vec3 direction) {
    vec3 dir = normalize(direction);
    float up = clamp(dir.y * 0.5 + 0.5, 0.0, 1.0);

    vec3 floor_color = vec3(0.035, 0.040, 0.050);
    vec3 horizon_color = vec3(0.20, 0.23, 0.28);
    vec3 ceiling_color = vec3(0.52, 0.56, 0.64);
    vec3 colour = mix(floor_color, horizon_color, smoothstep(0.0, 0.5, up));
    colour = mix(colour, ceiling_color, smoothstep(0.5, 1.0, up));

    // A wide smoothstep is what makes these read as softboxes: a hard disc would look
    // like a point light reflected in the surface.
    vec3 key_dir = normalize(vec3(-0.55, 0.78, 0.30));
    vec3 fill_dir = normalize(vec3(0.72, 0.42, -0.55));
    float key = smoothstep(0.84, 0.96, dot(dir, key_dir));
    float fill = smoothstep(0.88, 0.97, dot(dir, fill_dir));
    colour += vec3(1.00, 0.97, 0.92) * key * 1.45;
    colour += vec3(0.80, 0.88, 1.00) * fill * 0.85;
    return colour;
}

// A tangent along the surface's longitude: `cross(Y, N)` for the spheres and
// cylinders this shader is used with. At the poles the cross product degenerates, so
// fall back to the X axis there.
vec3 surface_tangent(vec3 normal) {
    vec3 tangent = cross(vec3(0.0, 1.0, 0.0), normal);
    if (dot(tangent, tangent) < 0.0001) {
        tangent = cross(vec3(1.0, 0.0, 0.0), normal);
    }
    return normalize(tangent);
}

void main() {
    vec4 color = u_color;
    if (u_has_texture > 0.5) {
        color *= texture2D(u_texture, v_uv);
    }

    vec3 normal = normalize(v_world_normal);
    vec3 to_light = normalize(-u_light_direction);
    vec3 to_eye = normalize(u_camera_position - v_world_position);
    float n_dot_v = max(dot(normal, to_eye), 0.0);

    float diffuse = max(dot(normal, to_light), 0.0);
    vec3 half_vector = normalize(to_light + to_eye);
    float n_dot_h = max(dot(normal, half_vector), 0.0);

    // Base Blinn-Phong highlight. With anisotropy the exponent drops along the
    // tangent, which widens the highlight in that direction and narrows it across it.
    float exponent = u_shininess;
    if (u_anisotropy > 0.0) {
        float along = dot(half_vector, surface_tangent(normal));
        exponent *= clamp(1.0 - u_anisotropy * along * along, 0.08, 1.0);
    }
    float specular = 0.0;
    if (diffuse > 0.0) {
        specular = pow(n_dot_h, exponent);
    }

    float metallic = clamp(u_metallic, 0.0, 1.0);
    vec3 surface = color.rgb * (1.0 - metallic);
    vec3 tint = mix(vec3(1.0), color.rgb, metallic);

    vec3 ambient = color.rgb * u_ambient_strength;
    vec3 direct = surface * u_light_color * diffuse;
    vec3 highlight = tint * u_light_color * specular * u_specular_strength;

    float ior = max(u_ior, 1.0);
    float dielectric_f0 = f0_from_ior(ior);
    float fresnel = dielectric_f0 + (1.0 - dielectric_f0) * pow(1.0 - n_dot_v, 5.0);
    vec3 reflect_dir = reflect(-to_eye, normal);
    vec3 reflection = studio_environment(reflect_dir);

    // A metal has no diffuse term, so the environment is what it reflects: the studio
    // gradient and the softboxes, tinted by the metal's own colour.
    vec3 metal_reflection = reflection * tint * metallic * mix(0.55, 1.0, fresnel);

    // Clearcoat: a second specular lobe with the coat's own roughness and IOR.
    vec3 clearcoat_contribution = vec3(0.0);
    if (u_clearcoat > 0.0) {
        float coat_f0 = f0_from_ior(max(u_clearcoat_ior, 1.0));
        float coat_fresnel = coat_f0 + (1.0 - coat_f0) * pow(1.0 - n_dot_v, 5.0);
        float roughness = clamp(u_clearcoat_roughness, 0.01, 1.0);
        float coat_exponent = clamp(2.0 / (roughness * roughness) - 2.0, 1.0, 256.0);
        float coat_spec = 0.0;
        if (diffuse > 0.0) {
            coat_spec = pow(n_dot_h, coat_exponent);
        }
        vec3 coat_light = u_light_color * coat_spec * u_specular_strength * coat_fresnel;
        vec3 coat_environment = reflection * coat_fresnel;
        clearcoat_contribution = (coat_light + coat_environment) * clamp(u_clearcoat, 0.0, 1.0);
    }

    // Transmission: refract the studio environment through the body. On total internal
    // reflection `refract` returns zero, so fall back to the mirror direction instead
    // of normalising a zero vector.
    vec3 glass = vec3(0.0);
    if (u_transmission > 0.0) {
        vec3 refracted_dir = refract(-to_eye, normal, 1.0 / ior);
        if (dot(refracted_dir, refracted_dir) < 0.0001) {
            refracted_dir = reflect(-to_eye, normal);
        }
        vec3 refracted = studio_environment(refracted_dir) * color.rgb;
        glass = mix(refracted, reflection, clamp(fresnel, 0.0, 1.0));
        glass += u_light_color * specular * u_specular_strength * 1.4;
    }

    vec3 lit = ambient + direct + highlight + metal_reflection + u_emissive;
    lit += clearcoat_contribution;
    lit = mix(lit, glass + clearcoat_contribution * 0.5, clamp(u_transmission, 0.0, 1.0));

    gl_FragColor = vec4(mix(lit, u_fog_color, fog_factor()), color.a);
}
