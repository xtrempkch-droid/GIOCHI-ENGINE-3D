//! Play-in-editor: the scene drawn by the real 3D renderer, in its own window.
//!
//! # Why its own window
//!
//! ADR-037 is explicit: a window carrying `SDL_WINDOW_OPENGL` and a 2D `SDL_Renderer` at the
//! same time makes SDL pick the software path on some drivers, and the editor's panels need
//! the 2D renderer. ADR-064 rejected an FBO for the same reason. So the preview opens a
//! second, OpenGL-only window, and the editor's window stays exactly as it was — which is
//! also what "the editor state is intact" means.
//!
//! On KMSDRM, SDL can only drive one window. [`play`] therefore reports the failure instead
//! of pretending: `Err` carries the driver's own message, and the editor shows it in the
//! status bar. A preview that silently does nothing would be the worst outcome of the three.
//!
//! # What "play" means here
//!
//! The scene is rendered as it is: meshes, colours, the scene's light, and the scene's camera
//! (or one framing the geometry). There is no simulation yet — movement, physics and game
//! logic arrive with the game in phases 41–45, which consume exactly this conversion
//! ([`PlayPlan`]). Calling phase 39 "play" and shipping a walking player would be inventing
//! scope the plan does not have.
//!
//! The user can look around: right-drag orbits, the wheel zooms. `Esc`, the window's ✕ or
//! `--frames` ends the preview and returns to the editor.

pub mod plan;

use std::time::Instant;

use giochi_engine::platform::{Platform, Window, WindowConfig};
use giochi_engine_3d::context::{self, GlesVersion};
use giochi_engine_3d::math3d::Color3D;
use giochi_engine_3d::render3d::RenderContext3D;
use giochi_engine_3d::scene::Scene;
use giochi_engine_3d::shader::BuiltinShader;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;

use crate::editor::OrbitCamera;

pub use plan::{summary, MeshSpec, PlayCamera, PlayInstance, PlayPlan};

/// How the preview window is opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayOptions {
    /// Window width.
    pub width: u32,
    /// Window height.
    pub height: u32,
    /// Window title.
    pub title: String,
    /// Render this many frames and return. `None` runs until the user stops it.
    pub frames: Option<u64>,
}

impl Default for PlayOptions {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            title: "giochi-editor — play".to_owned(),
            frames: None,
        }
    }
}

/// What the preview did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayStats {
    /// Frames rendered.
    pub frames: u64,
    /// The GL version string the driver gave.
    pub adapter: String,
    /// How the scene was summarised, for the status bar.
    pub summary: String,
}

/// Opens a preview window, draws `scene` until the user stops it, and returns.
///
/// `base` resolves relative `.obj` paths, normally the project root.
///
/// # Errors
///
/// - the video driver refuses a second window (KMSDRM);
/// - GL attributes or the context cannot be created;
/// - a mesh the plan asked for cannot be uploaded.
pub fn play(
    platform: &Platform,
    scene: &Scene,
    base: Option<&std::path::Path>,
    options: PlayOptions,
) -> Result<PlayStats, String> {
    let plan = PlayPlan::from_scene(scene, base);
    let requested = GlesVersion::from_env();
    context::configure_attributes(platform, requested).map_err(|error| error.to_string())?;
    let window = Window::new_opengl(
        platform,
        WindowConfig::new(options.width, options.height),
        &options.title,
    )
    .map_err(|error| error.to_string())?;
    let mut render =
        RenderContext3D::new(context::create(&window).map_err(|error| error.to_string())?);
    let adapter = render.adapter().to_owned();

    // Upload one entry per distinct spec: ten cubes are one upload and ten draws. A glTF
    // spec is *several* meshes (one per primitive), which is why an entry is a list of
    // pieces with their own materials rather than a single handle.
    let shader = render
        .create_builtin_shader(BuiltinShader::Phong)
        .map_err(|error| error.to_string())?;
    let textured_shader = render
        .create_builtin_shader(BuiltinShader::Textured)
        .map_err(|error| error.to_string())?;
    let studio_shader = render
        .create_builtin_shader(BuiltinShader::Studio)
        .map_err(|error| error.to_string())?;
    let mut meshes: Vec<Vec<Piece>> = Vec::with_capacity(plan.meshes.len());
    for spec in &plan.meshes {
        let pieces = match spec {
            MeshSpec::Obj { path } => {
                let handle = render
                    .load_obj_mesh(path)
                    .map_err(|error| format!("could not load {}: {error}", path.display()))?;
                vec![Piece {
                    handle,
                    material: None,
                }]
            }
            MeshSpec::Gltf { path } => {
                let loaded = render
                    .load_gltf_meshes(path)
                    .map_err(|error| format!("could not load {}: {error}", path.display()))?;
                loaded
                    .primitives
                    .iter()
                    .map(|(handle, material)| Piece {
                        handle: *handle,
                        material: material.clone(),
                    })
                    .collect()
            }
            _ => {
                let handle = match spec.primitive_values() {
                    Some(giochi_engine_3d::scene::Primitive::Cube { size }) => {
                        render.create_cube_mesh(size)
                    }
                    Some(giochi_engine_3d::scene::Primitive::Sphere {
                        radius,
                        rings,
                        segments,
                    }) => render.create_sphere_mesh(radius, rings, segments),
                    Some(giochi_engine_3d::scene::Primitive::Cylinder {
                        radius,
                        height,
                        segments,
                    }) => render.create_cylinder_mesh(radius, height, segments),
                    Some(giochi_engine_3d::scene::Primitive::Cone {
                        radius,
                        height,
                        segments,
                    }) => render.create_cone_mesh(radius, height, segments),
                    Some(giochi_engine_3d::scene::Primitive::SphereQuadrant {
                        radius,
                        rings,
                        segments,
                        quadrant,
                    }) => render.create_sphere_quadrant_mesh(radius, rings, segments, quadrant),
                    Some(giochi_engine_3d::scene::Primitive::Plane { size, subdivisions }) => {
                        render.create_plane_mesh(size, subdivisions)
                    }
                    None => continue,
                }
                .map_err(|error| format!("could not upload {spec:?}: {error}"))?;
                vec![Piece {
                    handle,
                    material: None,
                }]
            }
        };
        meshes.push(pieces);
    }
    let pieces_for = |spec: &MeshSpec| -> Option<&Vec<Piece>> {
        plan.meshes
            .iter()
            .position(|candidate| candidate == spec)
            .and_then(|index| meshes.get(index))
    };

    // Textures are uploaded lazily, one per distinct path, and a missing file falls
    // back to the flat-colour draw rather than failing the whole preview: a texture is
    // decoration, not structure.
    let mut textures: std::collections::HashMap<std::path::PathBuf, u64> =
        std::collections::HashMap::new();
    let mut texture_failures: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();

    render.set_light(plan.light);
    render.set_clear_color(Color3D::new(0.07, 0.09, 0.13, 1.0));

    // The studio environment: a backdrop with a radial gradient behind the scene and a
    // floor with a soft contact shadow under it, both sized from the scene's own bounds.
    // The spec asks for softboxes and a contact-shadow plane; a procedural gradient and
    // a shadow disc are the same look on a Phong-lite renderer without area lights.
    let studio = StudioSet::build(&mut render, &plan, textured_shader);

    let mut camera = OrbitCamera::looking_at(
        plan.camera.target,
        (plan.camera.position - plan.camera.target).length(),
    );
    camera.target = plan.camera.target;
    camera.fov_y = plan.camera.fov_y;

    let mut frames: u64 = 0;
    let mut last = Instant::now();
    loop {
        let started = Instant::now();
        let dt = (started - last).as_secs_f32();
        last = started;

        for event in platform.poll_events() {
            match event {
                Event::Quit { .. } => return Ok(stats(frames, adapter, &plan)),
                Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => return Ok(stats(frames, adapter, &plan)),
                Event::MouseMotion {
                    xrel,
                    yrel,
                    mousestate,
                    ..
                } => {
                    if mousestate.right() {
                        camera.orbit(xrel as f32, yrel as f32);
                    }
                }
                Event::MouseWheel { y, .. } => camera.zoom(y as f32),
                _ => {}
            }
        }
        let _ = dt;

        let (width, height) = window.drawable_size();
        let view = camera_camera(&camera, width, height);
        render.begin_frame(&window);
        if let Some(studio) = &studio {
            studio.draw(&mut render, &view);
        }
        for instance in &plan.instances {
            let Some(pieces) = pieces_for(&instance.mesh) else {
                continue;
            };
            for piece in pieces {
                // A glTF primitive's own material wins over the node's, because that is what
                // the file says and what its author saw in their editor. The node's colour
                // is the fallback for a primitive that names no material — which is also
                // what makes tinting a whole imported model by its scene node work.
                let material = match &piece.material {
                    Some(material) => material.to_material(),
                    None => instance.material,
                };
                // A texture the loader could not read is drawn flat-coloured: the
                // alternative — failing the preview — punishes the whole scene for one
                // missing image.
                let texture_handle = instance.texture.as_ref().and_then(|path| {
                    if texture_failures.contains(path) {
                        return None;
                    }
                    if let Some(handle) = textures.get(path).copied() {
                        return Some(handle);
                    }
                    match render.create_texture(path) {
                        Ok(handle) => {
                            textures.insert(path.clone(), handle);
                            Some(handle)
                        }
                        Err(error) => {
                            texture_failures.insert(path.clone());
                            log::warn!("could not load texture {}: {error}", path.display());
                            None
                        }
                    }
                });

                // A material that asks for clearcoat, transmission or anisotropy goes
                // through the studio shader; the others keep the plain Phong/textured
                // paths, which are cheaper and already pixel-tested.
                let result = if !instance.shading.is_default() {
                    render.draw_mesh_shaded(
                        piece.handle,
                        studio_shader,
                        texture_handle,
                        &instance.transform,
                        &view,
                        giochi_engine_3d::render3d::Surface::new(&material, &instance.shading),
                    )
                } else if let Some(handle) = texture_handle {
                    render.draw_mesh_textured(
                        piece.handle,
                        textured_shader,
                        handle,
                        &instance.transform,
                        &view,
                        &material,
                    )
                } else {
                    render.draw_mesh_material(
                        piece.handle,
                        shader,
                        &instance.transform,
                        &view,
                        &material,
                    )
                };
                result.map_err(|error| error.to_string())?;
            }
        }
        render.end_frame(&window);

        let error = render.take_gl_error();
        if error != 0 {
            return Err(format!("GL error 0x{error:04x} on frame {frames}"));
        }

        frames += 1;
        if options.frames.is_some_and(|limit| frames >= limit) {
            return Ok(stats(frames, adapter, &plan));
        }
    }
}

/// One uploaded mesh of a spec, with the material its file gave it.
#[derive(Debug, Clone)]
struct Piece {
    /// The GPU mesh.
    handle: u64,
    /// The material from the file (a glTF primitive), or `None` for a primitive or an OBJ.
    material: Option<giochi_engine_3d::mesh::GltfMaterial>,
}

fn stats(frames: u64, adapter: String, plan: &PlayPlan) -> PlayStats {
    PlayStats {
        frames,
        adapter,
        summary: summary(plan),
    }
}

/// The camera orbit camera as the 3D renderer's camera, for the window's current size.
fn camera_camera(
    camera: &OrbitCamera,
    width: u32,
    height: u32,
) -> giochi_engine_3d::math3d::Camera3D {
    let play = PlayCamera {
        position: camera.eye(),
        target: camera.target,
        up: camera.up(),
        fov_y: camera.fov_y,
        near: camera.near,
        far: camera.far,
    };
    play.to_camera3d(width, height)
}

/// The preview's studio environment: a radial-gradient backdrop and a contact-shadow
/// floor, both procedural and sized to the scene.
///
/// Built once per preview; drawn before the instances, so the scene sits inside it.
#[derive(Debug)]
struct StudioSet {
    /// The backdrop and floor meshes, as transforms over one shared quad.
    backdrop: Option<StudioPiece>,
    floor: Option<StudioPiece>,
    /// The textured shader the pieces draw with.
    textured: u64,
}

/// One piece of the studio: a plane mesh at a transform, drawn with a texture.
#[derive(Debug, Clone, Copy)]
struct StudioPiece {
    /// The plane mesh (uploaded once, size 1).
    mesh: u64,
    /// The procedural texture.
    texture: u64,
    /// Where and how big.
    transform: giochi_engine_3d::math3d::Transform3D,
    /// The tint over the texture.
    tint: giochi_engine_3d::math3d::Color3D,
}

impl StudioSet {
    /// Uploads the environment, or `None` when the scene has nothing to frame.
    fn build(render: &mut RenderContext3D, plan: &PlayPlan, textured: u64) -> Option<StudioSet> {
        let (min, max) = plan.bounds()?;
        let centre = [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ];
        let span = [
            (max[0] - min[0]).max(0.5),
            (max[1] - min[1]).max(0.5),
            (max[2] - min[2]).max(0.5),
        ];
        let radius = (span[0] * span[0] + span[2] * span[2]).sqrt().max(0.5);

        let plane = render.create_plane_mesh(1.0, 1).ok()?;
        let mut studio = StudioSet {
            backdrop: None,
            floor: None,
            textured,
        };

        // The backdrop: a vertical quad behind the scene, facing the camera's +Z side,
        // carrying the radial gradient.
        let (width, height, pixels) =
            crate::editor::procedural::Preset::RadialGradient.generate_rgba();
        if let Ok(texture) = render.create_texture_from_rgba(width, height, &pixels) {
            let transform = giochi_engine_3d::math3d::Transform3D {
                position: giochi_engine_3d::math3d::Vec3::new(
                    centre[0],
                    centre[1],
                    min[2] - radius * 1.6,
                ),
                scale: giochi_engine_3d::math3d::Vec3::new(
                    radius * 3.0,
                    radius * 3.0,
                    radius * 3.0,
                ),
                // Rotate the +Y plane by −90° around X so its face points at +Z, where
                // the preview camera stands.
                rotation: giochi_engine_3d::math3d::Quat::from_euler_angles(
                    std::f32::consts::FRAC_PI_2,
                    0.0,
                    0.0,
                ),
                ..giochi_engine_3d::math3d::Transform3D::default()
            };
            studio.backdrop = Some(StudioPiece {
                mesh: plane,
                texture,
                transform,
                tint: giochi_engine_3d::math3d::Color3D::WHITE,
            });
        }

        // The floor: a quad under the scene's lowest point, with the soft shadow disc
        // as its texture. White fades to black at the centre — the contact shadow.
        let (width, height, pixels) = crate::editor::procedural::Preset::SoftShadow.generate_rgba();
        if let Ok(texture) = render.create_texture_from_rgba(width, height, &pixels) {
            let transform = giochi_engine_3d::math3d::Transform3D {
                position: giochi_engine_3d::math3d::Vec3::new(centre[0], min[1] - 0.01, centre[2]),
                scale: giochi_engine_3d::math3d::Vec3::new(radius * 2.4, 1.0, radius * 2.4),
                ..giochi_engine_3d::math3d::Transform3D::default()
            };
            studio.floor = Some(StudioPiece {
                mesh: plane,
                texture,
                transform,
                // A mid-grey tint: the rim shows the floor, the centre is the shadow.
                tint: giochi_engine_3d::math3d::Color3D::new(0.42, 0.42, 0.44, 1.0),
            });
        }

        Some(studio)
    }

    /// Draws the environment, behind the scene's instances.
    fn draw(&self, render: &mut RenderContext3D, camera: &giochi_engine_3d::math3d::Camera3D) {
        for piece in [&self.backdrop, &self.floor].into_iter().flatten() {
            let material = giochi_engine_3d::render3d::Material {
                base_color: piece.tint,
                roughness: 0.9,
                ..giochi_engine_3d::render3d::Material::DEFAULT
            };
            let _ = render.draw_mesh_textured(
                piece.mesh,
                self.textured,
                piece.texture,
                &piece.transform,
                camera,
                &material,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_preview_is_a_whole_window() {
        let options = PlayOptions::default();
        assert_eq!(options.width, 1280);
        assert_eq!(options.height, 720);
        assert!(options.frames.is_none());
    }

    #[test]
    fn the_orbit_camera_becomes_a_3d_camera_with_the_same_framing() {
        let camera = OrbitCamera::default();
        let view = camera_camera(&camera, 1280, 720);
        assert!((view.position.to_glam() - camera.eye()).length() < 1e-4);
        assert!((view.target.to_glam() - camera.target).length() < 1e-4);
        assert!((view.fov_y - camera.fov_y).abs() < 1e-6);
    }
}
