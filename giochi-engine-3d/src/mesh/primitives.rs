//! Procedurally generated meshes.
//!
//! The example uses these instead of a committed `.obj`: a cube is 24 vertices of
//! arithmetic, and shipping a binary asset to CI (and to the release tarball) to prove
//! "the pipeline draws triangles" would add a failure mode without adding coverage.
//!
//! [`cube`] duplicates the eight corners into 24 vertices on purpose. Sharing them
//! would force one normal per corner, so every face would be lit as if it were the same
//! plane — a cube that looks like a sphere shaded flat.

use super::Vertex;

/// Vertices and indices of an axis-aligned cube centred on the origin.
///
/// `size` is the length of one edge. Six faces, four vertices each, counter-clockwise
/// winding seen from outside (GL's default front face, `GlState::front_face`).
pub fn cube(size: f32) -> (Vec<Vertex>, Vec<u32>) {
    let half = size * 0.5;

    // (normal, four corners in counter-clockwise order seen from outside)
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        // +X. Seen from +X the local "right" is -Z, so bottom-left is +Z.
        (
            [1.0, 0.0, 0.0],
            [
                [half, -half, half],
                [half, -half, -half],
                [half, half, -half],
                [half, half, half],
            ],
        ),
        // -X. Seen from -X the local "right" is +Z.
        (
            [-1.0, 0.0, 0.0],
            [
                [-half, -half, -half],
                [-half, -half, half],
                [-half, half, half],
                [-half, half, -half],
            ],
        ),
        // +Y. Seen from above the local "right" is +X and "up" is -Z.
        (
            [0.0, 1.0, 0.0],
            [
                [-half, half, half],
                [half, half, half],
                [half, half, -half],
                [-half, half, -half],
            ],
        ),
        // -Y
        (
            [0.0, -1.0, 0.0],
            [
                [-half, -half, -half],
                [half, -half, -half],
                [half, -half, half],
                [-half, -half, half],
            ],
        ),
        // +Z
        (
            [0.0, 0.0, 1.0],
            [
                [-half, -half, half],
                [half, -half, half],
                [half, half, half],
                [-half, half, half],
            ],
        ),
        // -Z
        (
            [0.0, 0.0, -1.0],
            [
                [half, -half, -half],
                [-half, -half, -half],
                [-half, half, -half],
                [half, half, -half],
            ],
        ),
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    for (normal, corners) in faces {
        let base = vertices.len() as u32;

        // UVs cover the whole face: (0,0) bottom-left to (1,1) top-right.
        for (corner, uv) in corners
            .iter()
            .zip([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
        {
            vertices.push(Vertex::new(*corner, normal, uv));
        }

        // Two triangles, counter-clockwise: 0-1-2 and 0-2-3.
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    (vertices, indices)
}

/// Vertices and indices of a horizontal plane centred on the origin.
///
/// `size` is the length of one edge, `subdivisions` how many quads per side. One quad
/// would be enough for a flat colour; more matter once phase 13 lights it, because a
/// single quad interpolates lighting across the whole floor.
pub fn plane(size: f32, subdivisions: u32) -> (Vec<Vertex>, Vec<u32>) {
    let steps = subdivisions.max(1);
    let half = size * 0.5;
    let step = size / steps as f32;

    let mut vertices = Vec::with_capacity(((steps + 1) * (steps + 1)) as usize);
    for row in 0..=steps {
        for column in 0..=steps {
            let x = -half + column as f32 * step;
            let z = -half + row as f32 * step;
            let u = column as f32 / steps as f32;
            let v = row as f32 / steps as f32;
            // +Y normal, counter-clockwise seen from above.
            vertices.push(Vertex::new([x, 0.0, z], [0.0, 1.0, 0.0], [u, v]));
        }
    }

    let mut indices = Vec::with_capacity((steps * steps * 6) as usize);
    let stride = steps + 1;
    for row in 0..steps {
        for column in 0..steps {
            let top_left = row * stride + column;
            let top_right = top_left + 1;
            let bottom_left = top_left + stride;
            let bottom_right = bottom_left + 1;

            // Counter-clockwise from above (+Y): this winding is what makes the floor
            // visible with culling on.
            indices.extend_from_slice(&[
                top_left,
                bottom_left,
                bottom_right,
                top_left,
                bottom_right,
                top_right,
            ]);
        }
    }

    (vertices, indices)
}

/// Vertices and indices of a UV sphere centred on the origin.
///
/// `radius` is the sphere's radius (so it is a *ball*, and the call site can name it
/// that), `rings` the number of latitude bands and `segments` the longitude divisions.
/// More rings than segments gives the poles less pinching for the same triangle count.
///
/// Normals are the normalised position: on a sphere the outward direction *is* the
/// radial vector, which makes the flat-lit version read as a ball rather than as a
/// faceted polyhedron.
pub fn sphere(radius: f32, rings: u32, segments: u32) -> (Vec<Vertex>, Vec<u32>) {
    let rings = rings.max(2);
    let segments = segments.max(3);

    let mut vertices = Vec::with_capacity(((rings + 1) * (segments + 1)) as usize);

    for ring in 0..=rings {
        // 0 at the north pole, PI at the south.
        let polar = std::f32::consts::PI * ring as f32 / rings as f32;
        let (sin_polar, cos_polar) = polar.sin_cos();

        for segment in 0..=segments {
            let azimuth = std::f32::consts::TAU * segment as f32 / segments as f32;
            let (sin_azimuth, cos_azimuth) = azimuth.sin_cos();

            let normal = [sin_polar * cos_azimuth, cos_polar, sin_polar * sin_azimuth];
            let position = [normal[0] * radius, normal[1] * radius, normal[2] * radius];
            // Equirectangular UV: `u` around, `v` from the south pole up.
            let uv = [
                segment as f32 / segments as f32,
                1.0 - ring as f32 / rings as f32,
            ];

            vertices.push(Vertex::new(position, normal, uv));
        }
    }

    // Two triangles per quad, counter-clockwise seen from outside.
    let mut indices = Vec::with_capacity((rings * segments * 6) as usize);
    let stride = segments + 1;
    for ring in 0..rings {
        for segment in 0..segments {
            let north_west = ring * stride + segment;
            let north_east = north_west + 1;
            let south_west = north_west + stride;
            let south_east = south_west + 1;

            // Order chosen so the triangle winds counter-clockwise seen from *outside*
            // the sphere: `sin(azimuth)` grows toward +Z, which is to the left when
            // looking inward along -X, so the naive quad order points every normal the
            // wrong way.
            //
            // The two guards are not symmetric, and getting them backwards leaves a
            // band of zero-area triangles at the north pole: at `ring == 0` the first two
            // vertices coincide, and at the last ring the last two do.
            if ring + 1 != rings {
                indices.extend_from_slice(&[north_west, south_east, south_west]);
            }
            if ring != 0 {
                indices.extend_from_slice(&[north_west, north_east, south_east]);
            }
        }
    }

    (vertices, indices)
}

/// Vertices and indices of a cylinder standing on the Y axis, centred on the origin.
///
/// `radius` is the cylinder's radius, `height` its extent along Y, `segments` the number
/// of sides. Flat shading: the side carries one radial normal per side, and each cap has
/// its own ring plus a centre vertex, so a lit cylinder reads as a cylinder and not as a
/// bloated cube.
pub fn cylinder(radius: f32, height: f32, segments: u32) -> (Vec<Vertex>, Vec<u32>) {
    let segments = segments.max(3);
    let half = height * 0.5;

    // The side ring is duplicated at the seam so the UVs run 0..=1 around without
    // wrapping backwards on the last side (the same trick the sphere uses).
    let mut vertices = Vec::with_capacity(((segments + 1) * 2 + (segments + 2) * 2) as usize);
    for segment in 0..=segments {
        let angle = std::f32::consts::TAU * segment as f32 / segments as f32;
        let (sin, cos) = angle.sin_cos();
        let normal = [cos, 0.0, sin];
        let uv = [segment as f32 / segments as f32, 0.0];
        vertices.push(Vertex::new([cos * radius, -half, sin * radius], normal, uv));
        vertices.push(Vertex::new(
            [cos * radius, half, sin * radius],
            normal,
            [uv[0], 1.0],
        ));
    }

    // Side: two triangles per side, counter-clockwise seen from outside. The order
    // (bottom_0, top_0, top_1) and (bottom_0, top_1, bottom_1) is what points the
    // geometric normal along the radial normal.
    let mut indices = Vec::with_capacity((segments * 6 + segments * 3 * 2) as usize);
    for segment in 0..segments {
        let bottom_0 = segment * 2;
        let top_0 = bottom_0 + 1;
        let bottom_1 = bottom_0 + 2;
        let top_1 = bottom_0 + 3;
        indices.extend_from_slice(&[bottom_0, top_0, top_1, bottom_0, top_1, bottom_1]);
    }

    // Caps: a centre vertex and a ring per cap, fanned. The top winds counter-clockwise
    // seen from +Y; the bottom is mirrored so its normal points down.
    let base = vertices.len() as u32;
    let top_center = base;
    vertices.push(Vertex::new([0.0, half, 0.0], [0.0, 1.0, 0.0], [0.5, 0.5]));
    for segment in 0..=segments {
        let angle = std::f32::consts::TAU * segment as f32 / segments as f32;
        let (sin, cos) = angle.sin_cos();
        vertices.push(Vertex::new(
            [cos * radius, half, sin * radius],
            [0.0, 1.0, 0.0],
            [(cos + 1.0) * 0.5, (sin + 1.0) * 0.5],
        ));
    }
    let top_ring = base + 1;
    for segment in 0..segments {
        indices.extend_from_slice(&[top_center, top_ring + segment, top_ring + segment + 1]);
    }

    let base = vertices.len() as u32;
    let bottom_center = base;
    vertices.push(Vertex::new([0.0, -half, 0.0], [0.0, -1.0, 0.0], [0.5, 0.5]));
    for segment in 0..=segments {
        let angle = std::f32::consts::TAU * segment as f32 / segments as f32;
        let (sin, cos) = angle.sin_cos();
        vertices.push(Vertex::new(
            [cos * radius, -half, sin * radius],
            [0.0, -1.0, 0.0],
            [(cos + 1.0) * 0.5, (sin + 1.0) * 0.5],
        ));
    }
    let bottom_ring = base + 1;
    for segment in 0..segments {
        indices.extend_from_slice(&[
            bottom_center,
            bottom_ring + segment + 1,
            bottom_ring + segment,
        ]);
    }

    (vertices, indices)
}

/// Vertices and indices of a cone with its apex on +Y, centred on the origin.
///
/// `radius` is the base's radius, `height` the extent along Y, `segments` the number of
/// sides. Flat shading, apex duplicated per side: a shared apex would interpolate the
/// normal around the cone and make it look like a smooth ball.
pub fn cone(radius: f32, height: f32, segments: u32) -> (Vec<Vertex>, Vec<u32>) {
    let segments = segments.max(3);
    let half = height * 0.5;
    let apex = [0.0, half, 0.0];

    // One side = two base corners + the apex, with the plane's own outward normal:
    // `(bottom_1 - apex) × (bottom_0 - apex)` points out and up, which is what a
    // flat-lit cone needs to read as a cone.
    let mut vertices = Vec::with_capacity((segments * 3 + segments + 2) as usize);
    let mut indices = Vec::with_capacity((segments * 3 + segments * 3) as usize);
    for segment in 0..segments {
        let angle_0 = std::f32::consts::TAU * segment as f32 / segments as f32;
        let angle_1 = std::f32::consts::TAU * (segment + 1) as f32 / segments as f32;
        let (sin_0, cos_0) = angle_0.sin_cos();
        let (sin_1, cos_1) = angle_1.sin_cos();
        let bottom_0 = [cos_0 * radius, -half, sin_0 * radius];
        let bottom_1 = [cos_1 * radius, -half, sin_1 * radius];

        let u = [
            bottom_1[0] - apex[0],
            bottom_1[1] - apex[1],
            bottom_1[2] - apex[2],
        ];
        let v = [
            bottom_0[0] - apex[0],
            bottom_0[1] - apex[1],
            bottom_0[2] - apex[2],
        ];
        let normal = normalise([
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]);

        let u_0 = segment as f32 / segments as f32;
        let u_1 = (segment + 1) as f32 / segments as f32;
        let base = vertices.len() as u32;
        vertices.push(Vertex::new(bottom_0, normal, [u_0, 0.0]));
        vertices.push(Vertex::new(apex, normal, [(u_0 + u_1) * 0.5, 1.0]));
        vertices.push(Vertex::new(bottom_1, normal, [u_1, 0.0]));
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    // The base disc, normal down: mirrored fan of the cylinder's top cap.
    let base = vertices.len() as u32;
    let center = base;
    vertices.push(Vertex::new([0.0, -half, 0.0], [0.0, -1.0, 0.0], [0.5, 0.5]));
    for segment in 0..=segments {
        let angle = std::f32::consts::TAU * segment as f32 / segments as f32;
        let (sin, cos) = angle.sin_cos();
        vertices.push(Vertex::new(
            [cos * radius, -half, sin * radius],
            [0.0, -1.0, 0.0],
            [(cos + 1.0) * 0.5, (sin + 1.0) * 0.5],
        ));
    }
    let ring = base + 1;
    for segment in 0..segments {
        indices.extend_from_slice(&[center, ring + segment + 1, ring + segment]);
    }

    (vertices, indices)
}

/// Which quarter of a sphere a patch covers.
///
/// The seams between quadrants meet exactly: every quadrant is generated by the same
/// formula at the shared boundary rows and columns, so four of them form a closed
/// sphere with a hard material edge instead of a gap (the "hard seam clip" a material
/// showcase wants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SphereQuadrant {
    /// Azimuth `0..π`, polar `0..π/2`: the north-east quarter, through +Z.
    TopLeft,
    /// Azimuth `π..2π`, polar `0..π/2`: the north-west quarter, through −Z.
    TopRight,
    /// Azimuth `0..π`, polar `π/2..π`: the south-east quarter.
    BottomLeft,
    /// Azimuth `π..2π`, polar `π/2..π`: the south-west quarter.
    BottomRight,
}

impl SphereQuadrant {
    /// Every quadrant, in a stable order.
    pub const ALL: [SphereQuadrant; 4] = [
        SphereQuadrant::TopLeft,
        SphereQuadrant::TopRight,
        SphereQuadrant::BottomLeft,
        SphereQuadrant::BottomRight,
    ];

    /// The menu label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
        }
    }

    /// The band-index ranges, in `(azimuth_start, azimuth_end, polar_start, polar_end)`
    /// over the **full** sphere's indices: azimuth `0..=segments`, polar `0..=rings`.
    ///
    /// Both halves share their boundary row and column (integer division puts the
    /// middle index in both ranges), which is what makes the four patches close into a
    /// sphere without cracks. Even `rings`/`segments` make the quadrants exact quarters;
    /// odd counts keep the seam but make one side a hair wider.
    pub const fn ranges(self, rings: u32, segments: u32) -> (u32, u32, u32, u32) {
        let polar_half = rings / 2;
        let azimuth_half = segments / 2;
        match self {
            Self::TopLeft => (0, azimuth_half, 0, polar_half),
            Self::TopRight => (azimuth_half, segments, 0, polar_half),
            Self::BottomLeft => (0, azimuth_half, polar_half, rings),
            Self::BottomRight => (azimuth_half, segments, polar_half, rings),
        }
    }
}

/// Vertices and indices of one quadrant of a UV sphere, centred on the origin.
///
/// `rings` and `segments` are the **full sphere's** counts — the patch uses the
/// quadrant's half of each — so four adjacent quadrants share exactly the vertices the
/// full [`sphere`] would generate at the seams. The winding and UVs are the sphere's:
/// counter-clockwise seen from outside, equirectangular UVs.
pub fn sphere_quadrant(
    radius: f32,
    rings: u32,
    segments: u32,
    quadrant: SphereQuadrant,
) -> (Vec<Vertex>, Vec<u32>) {
    let rings = rings.max(4);
    let segments = segments.max(4);
    let (azimuth_start, azimuth_end, polar_start, polar_end) = quadrant.ranges(rings, segments);

    let azimuth_bands = azimuth_end - azimuth_start;
    let polar_bands = polar_end - polar_start;
    let mut vertices = Vec::with_capacity(((azimuth_bands + 1) * (polar_bands + 1)) as usize);

    for ring in polar_start..=polar_end {
        let polar = std::f32::consts::PI * ring as f32 / rings as f32;
        let (sin_polar, cos_polar) = polar.sin_cos();
        for segment in azimuth_start..=azimuth_end {
            let azimuth = std::f32::consts::TAU * segment as f32 / segments as f32;
            let (sin_azimuth, cos_azimuth) = azimuth.sin_cos();

            let normal = [sin_polar * cos_azimuth, cos_polar, sin_polar * sin_azimuth];
            let position = [normal[0] * radius, normal[1] * radius, normal[2] * radius];
            let uv = [
                segment as f32 / segments as f32,
                1.0 - ring as f32 / rings as f32,
            ];

            vertices.push(Vertex::new(position, normal, uv));
        }
    }

    // The same triangle pattern as `sphere`, with the pole guards: at `ring == 0` the
    // first two vertices coincide and at the last ring the last two do.
    let stride = azimuth_bands + 1;
    let mut indices = Vec::with_capacity((azimuth_bands * polar_bands * 6) as usize);
    for ring in polar_start..polar_end {
        let row = ring - polar_start;
        for segment in 0..azimuth_bands {
            let north_west = row * stride + segment;
            let north_east = north_west + 1;
            let south_west = north_west + stride;
            let south_east = south_west + 1;
            if ring + 1 != rings {
                indices.extend_from_slice(&[north_west, south_east, south_west]);
            }
            if ring != 0 {
                indices.extend_from_slice(&[north_west, north_east, south_east]);
            }
        }
    }

    (vertices, indices)
}

/// A vector divided by its length, or zero when it has none.
fn normalise(vector: [f32; 3]) -> [f32; 3] {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    if length.abs() < 1e-9 {
        [0.0, 0.0, 0.0]
    } else {
        [vector[0] / length, vector[1] / length, vector[2] / length]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cube_has_24_vertices_and_36_indices() {
        let (vertices, indices) = cube(2.0);

        assert_eq!(vertices.len(), 24, "four per face, six faces");
        assert_eq!(indices.len(), 36, "two triangles per face");
    }

    #[test]
    fn every_cube_index_is_in_range() {
        let (vertices, indices) = cube(1.0);

        for index in &indices {
            assert!(
                (*index as usize) < vertices.len(),
                "index {index} is out of range"
            );
        }
    }

    #[test]
    fn cube_normals_are_unit_and_face_outwards() {
        let (vertices, _) = cube(2.0);

        for vertex in &vertices {
            let [x, y, z] = vertex.normal;
            let length = (x * x + y * y + z * z).sqrt();
            assert!((length - 1.0).abs() < 1e-6, "normal is not unit");

            // Each vertex sits on the face its normal points away from: the dot of
            // position and normal is positive (half the edge).
            let dot = vertex.position[0] * x + vertex.position[1] * y + vertex.position[2] * z;
            assert!(dot > 0.0, "normal points into the cube: {vertex:?}");
        }
    }

    #[test]
    fn every_cube_face_winds_counter_clockwise_seen_from_outside() {
        // A clockwise face is culled and the cube looks hollow. Checking only the first
        // face is not enough: the first version of `cube` had two faces wound backwards
        // and this test found them.
        let (vertices, indices) = cube(2.0);

        for (face, triangle) in indices.chunks_exact(6).enumerate() {
            let p0 = vertices[triangle[0] as usize].position;
            let p1 = vertices[triangle[1] as usize].position;
            let p2 = vertices[triangle[2] as usize].position;
            let normal = vertices[triangle[0] as usize].normal;

            let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];

            // The computed geometric normal must agree with the declared face normal.
            let dot = cross[0] * normal[0] + cross[1] * normal[1] + cross[2] * normal[2];
            assert!(
                dot > 0.0,
                "face {face} (normal {normal:?}) winds clockwise; cross = {cross:?}"
            );
        }
    }

    #[test]
    fn a_plane_has_the_expected_vertex_and_index_counts() {
        let (vertices, indices) = plane(10.0, 4);

        assert_eq!(vertices.len(), 25, "5x5 grid");
        assert_eq!(indices.len(), 4 * 4 * 6, "16 quads, two triangles each");
    }

    #[test]
    fn a_plane_with_zero_subdivisions_is_clamped_to_one_quad() {
        let (vertices, indices) = plane(1.0, 0);

        assert_eq!(vertices.len(), 4);
        assert_eq!(indices.len(), 6);
    }

    #[test]
    fn plane_indices_are_in_range_and_normals_point_up() {
        let (vertices, indices) = plane(4.0, 3);

        for index in &indices {
            assert!((*index as usize) < vertices.len());
        }
        for vertex in &vertices {
            assert_eq!(vertex.normal, [0.0, 1.0, 0.0]);
            assert_eq!(vertex.position[1], 0.0, "the plane is horizontal");
        }
    }

    #[test]
    fn a_sphere_has_the_expected_vertex_count() {
        let (vertices, _) = sphere(0.5, 8, 12);

        // (rings + 1) * (segments + 1): the duplicated seam column keeps the UVs sane.
        assert_eq!(vertices.len(), 9 * 13);
    }

    #[test]
    fn every_sphere_vertex_sits_on_the_radius_and_its_normal_is_radial() {
        let radius = 1.75;
        let (vertices, _) = sphere(radius, 6, 8);

        for vertex in &vertices {
            let [x, y, z] = vertex.position;
            let length = (x * x + y * y + z * z).sqrt();
            assert!(
                (length - radius).abs() < 1e-5,
                "vertex is at {length}, expected {radius}"
            );

            // Outward normal: the position and normal must point the same way.
            let dot = x * vertex.normal[0] + y * vertex.normal[1] + z * vertex.normal[2];
            assert!(dot > 0.0, "normal points inward: {vertex:?}");
        }
    }

    #[test]
    fn every_sphere_index_is_in_range() {
        let (vertices, indices) = sphere(1.0, 5, 7);

        for index in &indices {
            assert!(
                (*index as usize) < vertices.len(),
                "index {index} out of range"
            );
        }
        assert!(!indices.is_empty());
    }

    #[test]
    fn a_sphere_winds_counter_clockwise_seen_from_outside() {
        let (vertices, indices) = sphere(1.0, 6, 8);

        let mut checked = 0;
        for triangle in indices.chunks_exact(3) {
            let p0 = vertices[triangle[0] as usize].position;
            let p1 = vertices[triangle[1] as usize].position;
            let p2 = vertices[triangle[2] as usize].position;

            let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];

            // The centroid is inside the sphere, so an outward winding has a positive
            // dot with the centroid direction.
            let centroid = [
                (p0[0] + p1[0] + p2[0]) / 3.0,
                (p0[1] + p1[1] + p2[1]) / 3.0,
                (p0[2] + p1[2] + p2[2]) / 3.0,
            ];
            let dot = cross[0] * centroid[0] + cross[1] * centroid[1] + cross[2] * centroid[2];
            assert!(dot > 0.0, "triangle {triangle:?} winds inward");
            checked += 1;
        }
        assert!(checked > 20, "only {checked} triangles checked");
    }

    #[test]
    fn a_sphere_with_silly_subdivisions_still_produces_geometry() {
        let (vertices, indices) = sphere(1.0, 0, 0);

        assert!(vertices.len() >= 9, "rings and segments are clamped");
        assert!(!indices.is_empty());
    }

    #[test]
    fn a_plane_face_winds_counter_clockwise_seen_from_above() {
        let (vertices, indices) = plane(2.0, 1);

        let p0 = vertices[indices[0] as usize].position;
        let p1 = vertices[indices[1] as usize].position;
        let p2 = vertices[indices[2] as usize].position;

        let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let cross_y = u[2] * v[0] - u[0] * v[2];

        assert!(
            cross_y > 0.0,
            "the floor must wind counter-clockwise seen from +Y, got {cross_y}"
        );
    }

    #[test]
    fn a_cylinder_is_closed_and_every_index_is_in_range() {
        let (vertices, indices) = cylinder(0.5, 2.0, 12);

        // 2 side vertices per seam segment + 14 top cap (centre + ring) + 14 bottom cap.
        assert_eq!(vertices.len(), 2 * 13 + 14 + 14);
        for index in &indices {
            assert!(
                (*index as usize) < vertices.len(),
                "index {index} is out of range"
            );
        }
        assert!(!indices.is_empty());

        // The caps close the cylinder: the top and bottom centre vertices exist.
        assert!(vertices
            .iter()
            .any(|vertex| vertex.position == [0.0, 1.0, 0.0]));
        assert!(vertices
            .iter()
            .any(|vertex| vertex.position == [0.0, -1.0, 0.0]));
    }

    #[test]
    fn every_cylinder_side_winds_around_the_axis_and_outwards() {
        let (vertices, indices) = cylinder(1.0, 1.0, 16);

        // The side is the first 2·(segments+1) vertices; walk each side's two triangles
        // and check the geometric normal agrees with the declared radial normal.
        for side in 0..16 {
            let triangle = side * 2 * 3;
            for corner in 0..2 {
                let base = triangle + corner * 3;
                let (a, b, c) = (
                    vertices[indices[base] as usize].position,
                    vertices[indices[base + 1] as usize].position,
                    vertices[indices[base + 2] as usize].position,
                );
                let normal = vertices[indices[base] as usize].normal;
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let cross = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let dot = cross[0] * normal[0] + cross[1] * normal[1] + cross[2] * normal[2];
                assert!(
                    dot > 0.0,
                    "side {side} winds inward: {cross:?} vs {normal:?}"
                );
            }
        }
    }

    #[test]
    fn a_cylinder_with_silly_subdivisions_still_produces_geometry() {
        let (vertices, indices) = cylinder(1.0, 1.0, 0);

        assert!(vertices.len() >= 14, "segments are clamped to 3");
        assert!(!indices.is_empty());
    }

    #[test]
    fn a_cone_is_closed_and_its_side_normals_lean_outwards() {
        let (vertices, indices) = cone(0.5, 1.0, 10);

        for index in &indices {
            assert!((*index as usize) < vertices.len());
        }
        // Every side triangle: its declared normal must point out (positive radial dot
        // with the edge midpoint) and up (positive Y).
        for triangle in indices.chunks_exact(3).take(10) {
            let a = vertices[triangle[0] as usize].position;
            let normal = vertices[triangle[0] as usize].normal;
            let midpoint = [
                (a[0]
                    + vertices[triangle[1] as usize].position[0]
                    + vertices[triangle[2] as usize].position[0])
                    / 3.0,
                (a[1]
                    + vertices[triangle[1] as usize].position[1]
                    + vertices[triangle[2] as usize].position[1])
                    / 3.0,
                (a[2]
                    + vertices[triangle[1] as usize].position[2]
                    + vertices[triangle[2] as usize].position[2])
                    / 3.0,
            ];
            let radial = [midpoint[0], 0.0, midpoint[2]];
            let dot = normal[0] * radial[0] + normal[1] * radial[1] + normal[2] * radial[2];
            assert!(dot > 0.0, "cone normal {normal:?} points inward");
            assert!(normal[1] > 0.0, "cone normal {normal:?} does not lean up");
        }
        // The base centre exists and closes the cone.
        assert!(vertices.iter().any(|vertex| {
            vertex.normal == [0.0, -1.0, 0.0] && vertex.position == [0.0, -0.5, 0.0]
        }));
    }

    #[test]
    fn a_cone_with_silly_subdivisions_still_produces_geometry() {
        let (vertices, indices) = cone(1.0, 1.0, 1);

        assert!(vertices.len() >= 4 + 3, "one segment at least");
        assert!(!indices.is_empty());
    }

    #[test]
    fn the_four_quadrants_close_into_one_sphere_with_shared_seams() {
        // Adjacent quadrants must share exactly the boundary vertices the full sphere
        // would generate: a material showcase shows a hard *edge*, not a crack.
        let (rings, segments) = (16, 24);
        let full = sphere(1.0, rings, segments).0;
        let mut combined = Vec::new();
        for quadrant in SphereQuadrant::ALL {
            combined.extend(sphere_quadrant(1.0, rings, segments, quadrant).0);
        }

        // Every vertex of the full sphere appears among the quadrants' vertices. The
        // full sphere duplicates the seam column but not the seam *rows*, while the
        // quadrants duplicate their shared rows — so require at least the full count.
        assert!(combined.len() >= full.len());
        for expected in &full {
            assert!(
                combined
                    .iter()
                    .any(|vertex| vertex.position == expected.position),
                "missing seam vertex {:?}",
                expected.position
            );
        }
    }

    #[test]
    fn a_quadrant_has_the_expected_vertex_count_and_valid_indices() {
        let (rings, segments) = (16, 24);
        let (vertices, indices) = sphere_quadrant(0.5, rings, segments, SphereQuadrant::TopLeft);

        // (rings/2 + 1) polar rows × (segments/2 + 1) azimuth columns.
        assert_eq!(vertices.len(), ((9) * (13)) as usize);
        for index in &indices {
            assert!((*index as usize) < vertices.len());
        }
        assert!(!indices.is_empty());
    }

    #[test]
    fn a_quadrant_winds_counter_clockwise_seen_from_outside() {
        let (vertices, indices) = sphere_quadrant(1.0, 16, 24, SphereQuadrant::TopRight);

        let mut checked = 0;
        for triangle in indices.chunks_exact(3) {
            let a = vertices[triangle[0] as usize].position;
            let b = vertices[triangle[1] as usize].position;
            let c = vertices[triangle[2] as usize].position;
            let centroid = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let dot = cross[0] * centroid[0] + cross[1] * centroid[1] + cross[2] * centroid[2];
            assert!(dot > 0.0, "triangle {triangle:?} winds inward");
            checked += 1;
        }
        assert!(checked > 20, "only {checked} triangles checked");
    }

    #[test]
    fn a_quadrant_keeps_every_vertex_on_the_radius() {
        let radius = 1.75;
        let (vertices, _) = sphere_quadrant(radius, 12, 20, SphereQuadrant::BottomLeft);
        for vertex in &vertices {
            let [x, y, z] = vertex.position;
            let length = (x * x + y * y + z * z).sqrt();
            assert!((length - radius).abs() < 1e-5, "vertex at {length}");
        }
        // A bottom quadrant has no vertex above the equator and reaches the south pole.
        assert!(vertices.iter().all(|vertex| vertex.position[1] <= 1e-4));
        assert!(vertices
            .iter()
            .any(|vertex| vertex.position[1] < -radius + 1e-4));
    }

    #[test]
    fn quadrant_ranges_share_the_middle_row_and_column() {
        let (rings, segments) = (16, 24);
        let top = SphereQuadrant::TopLeft.ranges(rings, segments);
        let bottom = SphereQuadrant::BottomLeft.ranges(rings, segments);
        let right = SphereQuadrant::TopRight.ranges(rings, segments);

        assert_eq!(top.3, bottom.2, "polar halves share the equator row");
        assert_eq!(top.1, right.0, "azimuth halves share the seam column");
    }
}
