//! The studio shader: clearcoat, transmission and anisotropy on a real driver (DOD
//! criteria 10 and 17 exercise the material contract; this is the GPU half).
//!
//! What these tests can and cannot prove: GLES 2.0 has no shader introspection on a
//! compiled program without digging into uniforms, so the assertions are the observable
//! contract — the shader compiles, every uniform the renderer uploads is accepted
//! without a GL error, the frame receives the surface, and an unknown handle is
//! reported as `Ok(false)` instead of a silent black mesh.
//!
//! Skipped cleanly when no GL driver is available (`docs/3D.md` §5).

mod common;

use std::sync::MutexGuard;

use giochi_engine::platform::sdl::Platform;
use giochi_engine::platform::window::{Window, WindowConfig};
use giochi_engine_3d::context::{self, GlesVersion};
use giochi_engine_3d::math3d::{Camera3D, Color3D, Transform3D, Vec3};
use giochi_engine_3d::render3d::{Material, Shading, Surface};
use giochi_engine_3d::shader::BuiltinShader;
use giochi_engine_3d::RenderContext3D;

const SIZE: u32 = 96;
const BACKGROUND: Color3D = Color3D::new(0.0, 0.0, 0.0, 1.0);

fn headless() -> Option<(MutexGuard<'static, ()>, Platform, Window, RenderContext3D)> {
    let guard = common::platform_guard();
    common::set_headless_driver();
    let platform = Platform::new().ok()?;
    context::configure_attributes(&platform, GlesVersion::Gles2).ok()?;
    let window = Window::new_opengl(&platform, WindowConfig::new(SIZE, SIZE), "studio").ok()?;
    let render = RenderContext3D::new(context::create(&window).ok()?);
    Some((guard, platform, window, render))
}

fn lit_pixels(render: &RenderContext3D, width: u32, height: u32) -> usize {
    let pixels = render.read_pixels(width, height).expect("read back");
    pixels
        .chunks_exact(4)
        .filter(|pixel| pixel[0] > 0 || pixel[1] > 0 || pixel[2] > 0)
        .count()
}

fn coated_material() -> Material {
    Material {
        base_color: Color3D::new(0.16, 0.17, 0.19, 1.0),
        specular: 0.65,
        metallic: 0.9,
        roughness: 0.28,
        ..Material::DEFAULT
    }
}

fn showcase_shading() -> Shading {
    Shading {
        clearcoat: 1.0,
        clearcoat_roughness: 0.04,
        clearcoat_ior: 1.52,
        transmission: 0.0,
        ior: 1.33,
        anisotropy: 0.6,
    }
}

#[test]
fn a_clearcoat_surface_with_anisotropy_draws_without_a_gl_error() {
    let Some((_guard, _platform, window, mut render)) = headless() else {
        eprintln!("skipped: no OpenGL ES driver available");
        return;
    };

    let mesh = render.create_sphere_mesh(1.0, 16, 24).expect("sphere");
    let shader = render
        .create_builtin_shader(BuiltinShader::Studio)
        .expect("studio shader");
    let camera = Camera3D::new().with_aspect(1.0);
    let model = Transform3D::from_translation(Vec3::new(0.0, 0.0, -5.0));

    render.set_clear_color(BACKGROUND);
    render.begin_frame(&window);
    let drew = render
        .draw_mesh_shaded(
            mesh,
            shader,
            None,
            &model,
            &camera,
            Surface::new(&coated_material(), &showcase_shading()),
        )
        .expect("draw");
    assert!(drew, "the known handles must draw");

    let error = render.take_gl_error();
    assert_eq!(
        error, 0,
        "GL error 0x{error:04x} while drawing the studio shader"
    );

    let (width, height) = render.drawable_size();
    assert!(
        lit_pixels(&render, width, height) > 100,
        "the coated sphere did not reach the frame"
    );

    assert!(render.destroy_mesh(mesh));
    assert!(render.destroy_shader(shader));
}

#[test]
fn a_transmissive_droplet_draws_without_a_gl_error() {
    let Some((_guard, _platform, window, mut render)) = headless() else {
        eprintln!("skipped: no OpenGL ES driver available");
        return;
    };

    let mesh = render.create_sphere_mesh(1.0, 16, 24).expect("sphere");
    let shader = render
        .create_builtin_shader(BuiltinShader::Studio)
        .expect("studio shader");
    let camera = Camera3D::new().with_aspect(1.0);
    let model = Transform3D::from_translation(Vec3::new(0.0, 0.0, -5.0));
    let material = Material {
        base_color: Color3D::new(0.72, 0.82, 0.94, 1.0),
        specular: 1.0,
        roughness: 0.05,
        ..Material::DEFAULT
    };
    let shading = Shading {
        transmission: 1.0,
        ior: 1.33,
        ..Shading::DEFAULT
    };

    render.set_clear_color(BACKGROUND);
    render.begin_frame(&window);
    let drew = render
        .draw_mesh_shaded(
            mesh,
            shader,
            None,
            &model,
            &camera,
            Surface::new(&material, &shading),
        )
        .expect("draw");
    assert!(drew);

    let error = render.take_gl_error();
    assert_eq!(
        error, 0,
        "GL error 0x{error:04x} while drawing the transmissive droplet"
    );

    let (width, height) = render.drawable_size();
    assert!(
        lit_pixels(&render, width, height) > 100,
        "the glass droplet vanished: total internal reflection fell into a zero vector?"
    );

    assert!(render.destroy_mesh(mesh));
    assert!(render.destroy_shader(shader));
}

#[test]
fn a_textured_studio_surface_binds_its_texture() {
    let Some((_guard, _platform, window, mut render)) = headless() else {
        eprintln!("skipped: no OpenGL ES driver available");
        return;
    };

    const W: u32 = 8;
    const H: u32 = 8;
    let pixels = vec![255u8; (W * H * 4) as usize];
    let texture = render
        .create_texture_from_rgba(W, H, &pixels)
        .expect("procedural texture");
    let mesh = render.create_cube_mesh(2.0).expect("cube");
    let shader = render
        .create_builtin_shader(BuiltinShader::Studio)
        .expect("studio shader");
    let camera = Camera3D::new().with_aspect(1.0);
    let model = Transform3D::from_translation(Vec3::new(0.0, 0.0, -4.0));

    render.set_clear_color(BACKGROUND);
    render.begin_frame(&window);
    assert!(render
        .draw_mesh_shaded(
            mesh,
            shader,
            Some(texture),
            &model,
            &camera,
            Surface::new(&Material::DEFAULT, &Shading::DEFAULT),
        )
        .expect("draw"));
    let error = render.take_gl_error();
    assert_eq!(error, 0, "GL error 0x{error:04x} on a textured studio draw");

    assert!(render.destroy_texture(texture));
    assert!(render.destroy_mesh(mesh));
    assert!(render.destroy_shader(shader));
}

#[test]
fn an_unknown_texture_handle_is_reported_as_not_drawn() {
    let Some((_guard, _platform, window, mut render)) = headless() else {
        eprintln!("skipped: no OpenGL ES driver available");
        return;
    };

    let mesh = render.create_cube_mesh(1.0).expect("cube");
    let shader = render
        .create_builtin_shader(BuiltinShader::Studio)
        .expect("studio shader");
    let camera = Camera3D::new().with_aspect(1.0);
    let model = Transform3D::from_translation(Vec3::new(0.0, 0.0, -4.0));

    render.begin_frame(&window);
    let drew = render
        .draw_mesh_shaded(
            mesh,
            shader,
            Some(99),
            &model,
            &camera,
            Surface::new(&Material::DEFAULT, &Shading::DEFAULT),
        )
        .expect("an unknown handle is Ok(false), not an error");
    assert!(!drew);
    assert_eq!(render.take_gl_error(), 0);

    assert!(render.destroy_mesh(mesh));
    assert!(render.destroy_shader(shader));
}
