//! Indexed triangle mesh on the GPU.
//!
//! # VAOs are not core in GLES 2.0
//!
//! This is the trap the 3D extension warns about. `glGenVertexArrays` is core in GLES
//! 3.0; in 2.0 the same functionality lives in `GL_OES_vertex_array_object`, and a
//! driver may expose neither. So [`Mesh`] holds an optional VAO and, when there is
//! none, re-specifies the attribute pointers before every draw. The caller never sees
//! the difference.
//!
//! Because the attribute slots are fixed by `Program` (`ATTRIB_POSITION` and friends,
//! bound before linking), one VAO per mesh is valid for every program — which is what
//! makes the optional-VAO design work at all.

use glow::HasContext;

use super::skin::SkinVertex;
use super::Vertex;
use crate::context::InstancingBackend;
use crate::error::{Error3D, Result3D};
use crate::math3d::BoundingSphere;
use crate::shader::{
    Program, ATTRIB_INSTANCE_MODEL, ATTRIB_JOINTS, ATTRIB_NORMAL, ATTRIB_POSITION, ATTRIB_UV,
    ATTRIB_WEIGHTS,
};

/// Bytes per instance matrix: four `vec4` columns, which is one `Mat4`.
pub const INSTANCE_STRIDE: i32 = 16 * core::mem::size_of::<f32>() as i32;

/// Bytes per vertex, used as the attribute stride.
const STRIDE: i32 = core::mem::size_of::<Vertex>() as i32;

/// Bytes per skin entry, used as the skin attributes' stride.
const SKIN_STRIDE: i32 = core::mem::size_of::<SkinVertex>() as i32;

/// Forces the no-VAO path when set to `1`.
///
/// The fallback is the code that runs on a GLES 2.0 device without
/// `GL_OES_vertex_array_object`, and no development machine has that configuration. An
/// untested fallback is a fallback that does not work, so this switch lets the test
/// suite exercise both paths everywhere.
pub const FORCE_NO_VAO_ENV: &str = "GIOCHI_FORCE_NO_VAO";

fn vao_allowed() -> bool {
    !matches!(std::env::var(FORCE_NO_VAO_ENV).as_deref(), Ok("1"))
}

/// One material's slice of a mesh's index buffer.
///
/// Issue #19 §2.2 asks for several materials in **one** mesh so that a modelled object
/// with four textures is one upload and one handle, instead of four files or four
/// `MeshHandle`s the caller has to keep in step. The geometry is merged; the material
/// boundaries are this type, and the caller draws each slice with its own program.
///
/// `#[repr(C)]` and `u32` for `material_index` (the issue sketched `usize`) because this
/// is a value a C consumer may want to read: `usize` has no C type.
///
/// The ranges always tile `0..index_count` in order and never overlap — [`Mesh::from_parts`]
/// builds them, so a caller cannot hand in a range that reads another material's triangles.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SubMesh {
    /// First index of this slice, in indices (not bytes) from the start of the buffer.
    pub index_offset: u32,
    /// Number of indices in this slice. A multiple of three in any mesh built here.
    pub index_count: u32,
    /// Which material this slice belongs to, as counted by the loader.
    ///
    /// The engine does not interpret it; it is carried so a caller can match the slice
    /// against the material list it read alongside the geometry.
    pub material_index: u32,
}

/// One material's worth of geometry, as [`Mesh::from_parts`] takes it.
#[derive(Debug, Clone, Copy)]
pub struct MeshPart<'a> {
    /// Vertices of this slice, stored as given (indices are rebased onto the merge).
    pub vertices: &'a [Vertex],
    /// Triangle indices into `vertices`.
    pub indices: &'a [u32],
    /// Which material this slice belongs to.
    pub material_index: u32,
}

/// A mesh: one VBO, one index buffer, and a VAO when the driver has them.
#[derive(Debug)]
pub struct Mesh {
    vao: Option<glow::VertexArray>,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    index_count: i32,
    vertex_count: i32,
    /// Conservative world-space bounds of the vertices as uploaded.
    ///
    /// Computed once here instead of per draw: the frustum test only needs the model
    /// matrix, and rebuilding the bounds from the vertex buffer every frame would cost
    /// more than the draw it removes.
    bounds: BoundingSphere,
    /// Material slices, in index-buffer order. Never empty: a single-material mesh has
    /// one slice covering the whole buffer, which is what keeps
    /// `from_vertices_indices` backwards compatible.
    submeshes: Vec<SubMesh>,
    /// Per-vertex skin data, present only for a mesh built with it.
    ///
    /// A separate buffer rather than more fields in [`Vertex`]: a static mesh pays
    /// nothing, and the vertex stride every existing shader assumes stays 32 bytes.
    skin: Option<glow::Buffer>,
}

/// Concatenates the parts and computes the [`SubMesh`] slices.
///
/// Split out of [`Mesh::from_parts`] so the rules — ranges tile the buffer, indices name
/// their own part's vertices, no `u32` overflow — are testable without a GL context. A
/// GL test would need a display, and a validation rule that only runs on a machine with
/// a GPU is a rule that breaks on the console.
fn merge_parts<'a>(parts: &[MeshPart<'a>]) -> Result3D<(Vec<Vertex>, Vec<u32>, Vec<SubMesh>)> {
    if parts.is_empty() {
        return Err(Error3D::InvalidArgument(
            "a mesh needs at least one part".to_owned(),
        ));
    }

    let mut vertices: Vec<Vertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut submeshes: Vec<SubMesh> = Vec::with_capacity(parts.len());

    for part in parts {
        if part.vertices.is_empty() {
            return Err(Error3D::InvalidArgument(
                "a mesh needs at least one vertex".to_owned(),
            ));
        }
        if part.indices.is_empty() {
            return Err(Error3D::InvalidArgument(
                "a mesh needs at least one index".to_owned(),
            ));
        }
        if let Some(bad) = part
            .indices
            .iter()
            .find(|index| **index as usize >= part.vertices.len())
        {
            return Err(Error3D::InvalidArgument(format!(
                "index {bad} is out of range for {} vertices",
                part.vertices.len()
            )));
        }

        let base = u32::try_from(vertices.len()).map_err(|_| {
            Error3D::InvalidArgument("the merged mesh exceeds u32::MAX vertices".to_owned())
        })?;
        let index_offset = u32::try_from(indices.len()).map_err(|_| {
            Error3D::InvalidArgument("the merged mesh exceeds u32::MAX indices".to_owned())
        })?;
        let index_count = u32::try_from(part.indices.len())
            .map_err(|_| Error3D::InvalidArgument("a part exceeds u32::MAX indices".to_owned()))?;

        vertices
            .try_reserve(part.vertices.len())
            .map_err(|_| Error3D::InvalidArgument("out of memory merging vertices".to_owned()))?;
        indices
            .try_reserve(part.indices.len())
            .map_err(|_| Error3D::InvalidArgument("out of memory merging indices".to_owned()))?;

        vertices.extend_from_slice(part.vertices);
        // Rebase: each part's indices count from its own first vertex.
        indices.extend(part.indices.iter().map(|index| index + base));
        submeshes.push(SubMesh {
            index_offset,
            index_count,
            material_index: part.material_index,
        });
    }

    Ok((vertices, indices, submeshes))
}

impl Mesh {
    /// Uploads `vertices` and `indices`.
    ///
    /// # Errors
    ///
    /// [`Error3D::InvalidArgument`] for an empty mesh or an index out of range —
    /// a bad index is a GPU-side out-of-bounds read, which on a console shows up as a
    /// flickering surface with no error at all.
    pub fn from_vertices_indices(
        gl: &glow::Context,
        vertices: &[Vertex],
        indices: &[u32],
    ) -> Result3D<Self> {
        Self::from_parts(
            gl,
            &[MeshPart {
                vertices,
                indices,
                material_index: 0,
            }],
        )
    }

    /// Uploads geometry from several materials as **one** mesh.
    ///
    /// The vertices and indices are concatenated in the order given, each part's indices
    /// rebased onto its own vertices, and the material boundaries recorded as
    /// [`SubMesh`] slices. Draw them with [`Mesh::draw_submesh`] and the program that
    /// belongs to each material; the whole mesh with [`Mesh::draw`].
    ///
    /// # Errors
    ///
    /// [`Error3D::InvalidArgument`] for an empty `parts`, an empty part, an index out of
    /// range for *its own* part's vertices, or a merged buffer that would not fit a
    /// `u32` index — the last one matters because GLES 2.0 without
    /// `GL_OES_element_index_uint` is limited to 16-bit indices, and a silent truncation
    /// is a wrong mesh rather than an error.
    pub fn from_parts(gl: &glow::Context, parts: &[MeshPart<'_>]) -> Result3D<Self> {
        Self::from_parts_skinned(gl, parts, None)
    }

    /// [`Self::from_parts`] with per-vertex skin data.
    ///
    /// `skin` must have one entry per merged vertex, in the same order the parts are
    /// concatenated. `None` is exactly [`Self::from_parts`].
    ///
    /// # Errors
    ///
    /// Everything [`Self::from_parts`] rejects, plus a `skin` length that does not match
    /// the merged vertex count — a mismatch would shift every influence onto the wrong
    /// vertex, which looks like a mesh that twitches rather than like a bug.
    pub fn from_parts_skinned(
        gl: &glow::Context,
        parts: &[MeshPart<'_>],
        skin: Option<&[SkinVertex]>,
    ) -> Result3D<Self> {
        let (vertices, indices, submeshes) = merge_parts(parts)?;
        if let Some(skin) = skin {
            if skin.len() != vertices.len() {
                return Err(Error3D::InvalidArgument(format!(
                    "skin data has {} entries for {} vertices",
                    skin.len(),
                    vertices.len()
                )));
            }
        }

        // SAFETY: every call below is GLES 2.0 (buffers always, VAO optionally). The

        // SAFETY: every call below is GLES 2.0 (buffers always, VAO optionally). The
        // buffers are deleted on the error paths.
        unsafe {
            let vbo = gl
                .create_buffer()
                .map_err(|err| Error3D::GlObject(format!("glGenBuffers (VBO): {err}")))?;
            let ebo = match gl.create_buffer() {
                Ok(ebo) => ebo,
                Err(err) => {
                    gl.delete_buffer(vbo);
                    return Err(Error3D::GlObject(format!("glGenBuffers (EBO): {err}")));
                }
            };

            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(&vertices),
                glow::STATIC_DRAW,
            );
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(&indices),
                glow::STATIC_DRAW,
            );

            let skin_vbo = match skin {
                Some(skin) => {
                    let buffer = match gl.create_buffer() {
                        Ok(buffer) => buffer,
                        Err(err) => {
                            gl.delete_buffer(vbo);
                            gl.delete_buffer(ebo);
                            return Err(Error3D::GlObject(format!("glGenBuffers (skin): {err}")));
                        }
                    };
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
                    gl.buffer_data_u8_slice(
                        glow::ARRAY_BUFFER,
                        bytemuck::cast_slice(skin),
                        glow::STATIC_DRAW,
                    );
                    Some(buffer)
                }
                None => None,
            };

            let bounds =
                BoundingSphere::from_positions(vertices.iter().map(|vertex| vertex.position))
                    .unwrap_or_else(|| BoundingSphere::new(crate::math3d::Vec3::ZERO, 0.0));

            let mut mesh = Self {
                vao: None,
                vbo,
                ebo,
                index_count: indices.len() as i32,
                vertex_count: vertices.len() as i32,
                bounds,
                submeshes,
                skin: skin_vbo,
            };

            // Optional: GLES 3.0 core, or the OES extension. A driver may have neither.
            let created = if vao_allowed() {
                Some(gl.create_vertex_array())
            } else {
                None
            };

            match created {
                Some(Ok(vao)) => {
                    gl.bind_vertex_array(Some(vao));
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
                    mesh.specify_attributes(gl);
                    // The skin buffer is fixed per mesh, so it belongs inside the VAO as
                    // much as the position buffer does.
                    mesh.specify_skin_attributes(gl);
                    gl.bind_vertex_array(None);
                    mesh.vao = Some(vao);
                }
                Some(Err(_)) | None => {
                    log::debug!(
                        "no vertex array objects here (GLES 2.0 without \
                         GL_OES_vertex_array_object, or {FORCE_NO_VAO_ENV}=1); \
                         specifying attributes per draw"
                    );
                }
            }

            // Leave the global state clean: a stray bound EBO is the classic reason a
            // later mesh draws with the previous mesh's indices.
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);

            Ok(mesh)
        }
    }

    /// Points the fixed attribute slots at this mesh's VBO.
    ///
    /// # Safety
    ///
    /// The caller must have the VBO bound to `GL_ARRAY_BUFFER`.
    unsafe fn specify_attributes(&self, gl: &glow::Context) {
        // position: 3 floats at offset 0
        gl.enable_vertex_attrib_array(ATTRIB_POSITION);
        gl.vertex_attrib_pointer_f32(ATTRIB_POSITION, 3, glow::FLOAT, false, STRIDE, 0);

        // normal: 3 floats at offset 12
        gl.enable_vertex_attrib_array(ATTRIB_NORMAL);
        gl.vertex_attrib_pointer_f32(ATTRIB_NORMAL, 3, glow::FLOAT, false, STRIDE, 12);

        // uv: 2 floats at offset 24
        gl.enable_vertex_attrib_array(ATTRIB_UV);
        gl.vertex_attrib_pointer_f32(ATTRIB_UV, 2, glow::FLOAT, false, STRIDE, 24);
    }

    /// Points the two skin slots at the skin VBO, when the mesh has one.
    ///
    /// `u8x4` with `normalized = true` is what makes `255` a weight of `1.0` on the GPU
    /// without a shader conversion. `glow`'s `vertex_attrib_pointer_f32` takes the GL type
    /// as an argument despite its name, so the unsigned-byte form goes through the same
    /// call as the float attributes.
    ///
    /// # Safety
    ///
    /// The caller must have the skin VBO bound to `GL_ARRAY_BUFFER`.
    unsafe fn specify_skin_attributes(&self, gl: &glow::Context) {
        let Some(skin) = self.skin else {
            return;
        };
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(skin));

        gl.enable_vertex_attrib_array(ATTRIB_JOINTS);
        gl.vertex_attrib_pointer_f32(ATTRIB_JOINTS, 4, glow::UNSIGNED_BYTE, false, SKIN_STRIDE, 0);

        gl.enable_vertex_attrib_array(ATTRIB_WEIGHTS);
        gl.vertex_attrib_pointer_f32(ATTRIB_WEIGHTS, 4, glow::UNSIGNED_BYTE, true, SKIN_STRIDE, 4);
    }

    /// Enables or disables the skin attributes for a draw.
    ///
    /// Disabling matters as much as enabling: a program that does not declare `a_joints`
    /// must not be handed them, and leaving them enabled leaks the state into the next
    /// mesh's draw.
    fn bind_skin_attributes(&self, gl: &glow::Context) {
        if self.skin.is_some() {
            // SAFETY: the VBO is this mesh's, and the draw path binds it.
            unsafe { self.specify_skin_attributes(gl) };
        } else {
            // SAFETY: core GLES 2.0 attribute state.
            unsafe {
                gl.disable_vertex_attrib_array(ATTRIB_JOINTS);
                gl.disable_vertex_attrib_array(ATTRIB_WEIGHTS);
            }
        }
    }

    /// `true` when the mesh carries per-vertex skin data.
    pub fn has_skin(&self) -> bool {
        self.skin.is_some()
    }

    /// Draws the mesh as triangles.
    ///
    /// The program is unused in this signature on purpose: attribute slots are fixed,
    /// so the mesh does not need to know which shader will shade it. It is taken as a
    /// parameter to make that contract explicit at the call site rather than an
    /// assumption in a comment.
    pub fn draw(&self, gl: &glow::Context, _program: &Program) {
        // SAFETY: core GLES 2.0 draw path. Whether the attributes come from a VAO or
        // are re-specified, the buffers are the ones this mesh owns.
        unsafe {
            match self.vao {
                Some(vao) => gl.bind_vertex_array(Some(vao)),
                None => {
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
                    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
                    self.specify_attributes(gl);
                    self.bind_skin_attributes(gl);
                }
            }

            gl.draw_elements(glow::TRIANGLES, self.index_count, glow::UNSIGNED_INT, 0);

            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
        }
    }

    /// The material slices, in index-buffer order. Never empty.
    pub fn submeshes(&self) -> &[SubMesh] {
        &self.submeshes
    }

    /// Draws one material slice as triangles.
    ///
    /// The offset is passed to the GPU in **bytes** because `glDrawElements` counts in
    /// indices and offsets in bytes — a mixed unit that silently draws the wrong
    /// triangles when got wrong, which is why it is computed here once.
    pub fn draw_submesh(&self, gl: &glow::Context, _program: &Program, submesh: &SubMesh) {
        let offset = (submesh.index_offset as usize * core::mem::size_of::<u32>()) as i32;
        // SAFETY: same draw path as `draw`, with a range the constructor derived from the
        // parts; `merge_parts` guarantees `offset + count` stays inside the buffer.
        unsafe {
            match self.vao {
                Some(vao) => gl.bind_vertex_array(Some(vao)),
                None => {
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
                    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
                    self.specify_attributes(gl);
                    self.bind_skin_attributes(gl);
                }
            }

            gl.draw_elements(
                glow::TRIANGLES,
                submesh.index_count as i32,
                glow::UNSIGNED_INT,
                offset,
            );

            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
        }
    }

    /// Draws `instance_count` copies of this mesh in one call.
    ///
    /// `instance_vbo` holds `instance_count` column-major `mat4` values, uploaded by
    /// the caller; attributes 3..6 read one four-float column each, advancing once per
    /// instance.
    ///
    /// # The mesh VAO is deliberately not used here
    ///
    /// `glVertexAttribDivisor` is *vertex array state*. Enabling it on a mesh's VAO
    /// would leave the divisor set for that mesh's next non-instanced draw, where
    /// attributes 3..6 would then be read from a buffer that is not bound — undefined
    /// values, or an immediate GL error. So the instanced path binds no VAO and
    /// re-specifies every attribute for the duration of the call. Seven
    /// `vertexAttribPointer` calls per instanced draw is nothing next to the N draws
    /// it replaces.
    ///
    /// # Safety
    ///
    /// The caller must have `program` bound, the GL context current, and
    /// `instance_vbo` filled with at least `instance_count` matrices.
    pub(crate) unsafe fn draw_instanced(
        &self,
        gl: &glow::Context,
        backend: InstancingBackend,
        instance_vbo: glow::Buffer,
        instance_count: i32,
    ) {
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        self.specify_attributes(gl);
        // The divisor default is the only sensible one for mesh attributes, but a
        // previous instanced draw may have left 1 on these slots — `bind_vertex_array(None)`
        // does not reset it, because with no VAO bound the state is per-attribute global.
        for slot in [ATTRIB_POSITION, ATTRIB_NORMAL, ATTRIB_UV] {
            backend.vertex_attrib_divisor(gl, slot, 0);
        }

        gl.bind_buffer(glow::ARRAY_BUFFER, Some(instance_vbo));
        for column in 0..4u32 {
            let slot = ATTRIB_INSTANCE_MODEL + column;
            gl.enable_vertex_attrib_array(slot);
            gl.vertex_attrib_pointer_f32(
                slot,
                4,
                glow::FLOAT,
                false,
                INSTANCE_STRIDE,
                (column as i32) * 4 * core::mem::size_of::<f32>() as i32,
            );
            backend.vertex_attrib_divisor(gl, slot, 1);
        }

        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
        backend.draw_elements_instanced(
            gl,
            glow::TRIANGLES,
            self.index_count,
            glow::UNSIGNED_INT,
            0,
            instance_count,
        );

        // Leave nothing enabled that a following non-instanced draw would inherit.
        for slot in [3, 4, 5, 6] {
            backend.vertex_attrib_divisor(gl, slot, 0);
            gl.disable_vertex_attrib_array(slot);
        }
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
    }

    /// Number of indices, i.e. three per triangle.
    pub fn index_count(&self) -> u32 {
        self.index_count as u32
    }

    /// Conservative bounds of the uploaded vertices.
    ///
    /// Used by the renderer's frustum culling; a caller can use it for a scene's own
    /// broad phase. It is in the mesh's local space and must be transformed by the same
    /// model matrix as the draw.
    pub fn bounds(&self) -> BoundingSphere {
        self.bounds
    }

    /// Number of unique vertices.
    pub fn vertex_count(&self) -> u32 {
        self.vertex_count as u32
    }

    /// Whether this mesh uses a vertex array object.
    pub fn uses_vao(&self) -> bool {
        self.vao.is_some()
    }

    /// The raw GL names this mesh owns, for tests that must prove they were deleted.
    ///
    /// Exists only for the regression test: the registry leak it catches was invisible
    /// precisely because nothing could ask the driver "is this buffer still alive after
    /// `destroy`".
    #[cfg(test)]
    pub(crate) fn gl_names(&self) -> (Option<glow::VertexArray>, glow::Buffer, glow::Buffer) {
        (self.vao, self.vbo, self.ebo)
    }

    /// Releases every GL object.
    ///
    /// Explicit for the same reason as [`Program::destroy`]: a `Drop` impl cannot see
    /// the context. The registry calls this on `destroy_mesh`.
    pub fn destroy(self, gl: &glow::Context) {
        // SAFETY: the objects belong to `gl`, and `self` is consumed so none is deleted
        // twice.
        unsafe {
            if let Some(vao) = self.vao {
                gl.delete_vertex_array(vao);
            }
            gl.delete_buffer(self.vbo);
            gl.delete_buffer(self.ebo);
            if let Some(skin) = self.skin {
                gl.delete_buffer(skin);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stride_matches_the_vertex_size() {
        // A wrong stride shifts every attribute by four bytes per component and
        // produces geometry that looks like noise.
        assert_eq!(STRIDE as usize, core::mem::size_of::<Vertex>());
        assert_eq!(STRIDE, 32);
    }

    #[test]
    fn the_attribute_offsets_are_the_documented_ones() {
        // These numbers are duplicated in `specify_attributes`; pinning them here is
        // what makes the duplicates safe.
        assert_eq!(core::mem::offset_of!(Vertex, position), 0);
        assert_eq!(core::mem::offset_of!(Vertex, normal), 12);
        assert_eq!(core::mem::offset_of!(Vertex, uv), 24);
    }

    #[test]
    fn the_attribute_slots_are_distinct() {
        let slots = [ATTRIB_POSITION, ATTRIB_NORMAL, ATTRIB_UV];
        let mut sorted = slots.to_vec();
        sorted.sort_unstable();
        sorted.dedup();

        assert_eq!(sorted.len(), slots.len(), "two attributes share a slot");
    }

    // ---- SubMesh (issue #19 §2.2) ------------------------------------------------
    //
    // `merge_parts` is a free function precisely so these run without a GPU: the rules it
    // enforces are the ones that decide whether a draw reads another material's
    // triangles, and a rule only tested on a machine with a display is a rule the console
    // still gets wrong.

    fn triangle(x: f32) -> ([Vertex; 3], [u32; 3]) {
        (
            [
                Vertex::new([x, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0]),
                Vertex::new([x + 1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0]),
                Vertex::new([x, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0]),
            ],
            [0, 1, 2],
        )
    }

    #[test]
    fn two_parts_tile_the_index_buffer_in_order() {
        let (v0, i0) = triangle(0.0);
        let (v1, i1) = triangle(4.0);
        let parts = [
            MeshPart {
                vertices: &v0,
                indices: &i0,
                material_index: 0,
            },
            MeshPart {
                vertices: &v1,
                indices: &i1,
                material_index: 1,
            },
        ];
        let (vertices, indices, submeshes) = merge_parts(&parts).expect("merge");

        assert_eq!(vertices.len(), 6);
        assert_eq!(indices.len(), 6);
        assert_eq!(
            submeshes,
            vec![
                SubMesh {
                    index_offset: 0,
                    index_count: 3,
                    material_index: 0
                },
                SubMesh {
                    index_offset: 3,
                    index_count: 3,
                    material_index: 1
                },
            ]
        );

        // The slices tile the buffer with no gap and no overlap -- the property that makes
        // `draw_submesh` unable to read the neighbour's triangles.
        let mut next = 0u32;
        for slice in &submeshes {
            assert_eq!(slice.index_offset, next);
            next += slice.index_count;
        }
        assert_eq!(next as usize, indices.len());
    }

    #[test]
    fn the_second_part_indices_are_rebased_onto_its_own_vertices() {
        let (v0, i0) = triangle(0.0);
        let (v1, i1) = triangle(4.0);
        let parts = [
            MeshPart {
                vertices: &v0,
                indices: &i0,
                material_index: 0,
            },
            MeshPart {
                vertices: &v1,
                indices: &i1,
                material_index: 1,
            },
        ];
        let (_, indices, _) = merge_parts(&parts).expect("merge");
        // Part 0 keeps 0,1,2; part 1 shifts by its base of 3.
        assert_eq!(indices, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_part_with_an_out_of_range_index_is_rejected_against_its_own_vertices() {
        let (v0, i0) = triangle(0.0);
        let (v1, _) = triangle(4.0);
        // Index 9 is valid for the merged 6 vertices? No -- it must be rejected against
        // this part's own three, which is the bug a merge-then-validate would let through.
        let bad = [0u32, 1, 9];
        let parts = [
            MeshPart {
                vertices: &v0,
                indices: &i0,
                material_index: 0,
            },
            MeshPart {
                vertices: &v1,
                indices: &bad,
                material_index: 1,
            },
        ];
        let error = merge_parts(&parts).expect_err("index 9 is out of range for 3 vertices");
        assert!(matches!(error, Error3D::InvalidArgument(_)));
    }

    #[test]
    fn an_empty_part_or_an_empty_part_list_is_rejected() {
        assert!(matches!(
            merge_parts(&[]).expect_err("no parts"),
            Error3D::InvalidArgument(_)
        ));

        let (v0, i0) = triangle(0.0);
        let empty_vertices: [Vertex; 0] = [];
        let parts = [MeshPart {
            vertices: &empty_vertices,
            indices: &i0,
            material_index: 0,
        }];
        assert!(matches!(
            merge_parts(&parts).expect_err("empty part"),
            Error3D::InvalidArgument(_)
        ));

        let empty_indices: [u32; 0] = [];
        let parts = [MeshPart {
            vertices: &v0,
            indices: &empty_indices,
            material_index: 0,
        }];
        assert!(matches!(
            merge_parts(&parts).expect_err("no indices"),
            Error3D::InvalidArgument(_)
        ));
    }

    #[test]
    fn a_single_part_is_the_backwards_compatible_case() {
        let (v0, i0) = triangle(0.0);
        let parts = [MeshPart {
            vertices: &v0,
            indices: &i0,
            material_index: 0,
        }];
        let (vertices, indices, submeshes) = merge_parts(&parts).expect("merge");
        assert_eq!(vertices.len(), 3);
        assert_eq!(indices, vec![0, 1, 2]);
        assert_eq!(
            submeshes,
            vec![SubMesh {
                index_offset: 0,
                index_count: 3,
                material_index: 0
            }]
        );
    }

    #[test]
    fn an_empty_submesh_list_is_reported_by_the_default_shape() {
        // `submeshes()` never returns empty for a mesh built here; this pins the other
        // half of the contract -- a `SubMesh::default()` is offset 0, count 0, material 0,
        // so a caller that zeroes one draws nothing rather than everything.
        let empty = SubMesh::default();
        assert_eq!(empty.index_offset, 0);
        assert_eq!(empty.index_count, 0);
    }
}
