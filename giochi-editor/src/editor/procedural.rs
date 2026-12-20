//! Procedural texture generation, for the editor's material showcase.
//!
//! A "material showcase" scene needs surfaces a flat colour cannot suggest: brushed
//! metal with directional streaks, a woven jute fabric, linen's fine noise, wood with
//! growth rings, veins and cracks. These are all simple pixel functions, so the editor
//! generates them instead of shipping binary assets — one module, deterministic
//! (a seeded hash, no `rand`), and written as BMP so every loader in the pipeline
//! (SDL_image in the editor, the 3D renderer, the game) reads them without a new
//! dependency.
//!
//! # Why BMP and not PNG
//!
//! Writing a PNG needs an encoder; the workspace's PNG decoding comes from SDL_image,
//! which only reads. BMP 24-bit is twenty lines of header arithmetic, lossless, and the
//! engine already ships `.bmp` assets, so the format is known to work end to end.
//!
//! # Deterministic on purpose
//!
//! The hash is seeded by constants, so the same scene generated on two machines gets
//! the same textures — and the tests can pin every pixel.

/// The side of every generated texture, in pixels.
pub const SIZE: u32 = 256;

/// One generated texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProceduralTexture {
    /// The file name, e.g. `brushed_metal.bmp`.
    pub file_name: &'static str,
    /// The full BMP bytes.
    pub bytes: Vec<u8>,
}

/// A preset a showcase material uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Preset {
    /// Dark brushed metal: horizontal streaks on a cool grey.
    BrushedMetal,
    /// Jute weave: over-under warp and weft in warm tan.
    Weave,
    /// Light linen: fine speckled noise, near-white.
    Linen,
    /// Wood: growth rings, veins and cracks on brown.
    Wood,
    /// A radial studio backdrop gradient.
    RadialGradient,
    /// A soft contact shadow: dark centre fading to white, tinted by the material.
    SoftShadow,
}

impl Preset {
    /// Every preset, in a stable order.
    pub const ALL: [Preset; 6] = [
        Preset::BrushedMetal,
        Preset::Weave,
        Preset::Linen,
        Preset::Wood,
        Preset::RadialGradient,
        Preset::SoftShadow,
    ];

    /// The file name the texture is written under.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::BrushedMetal => "brushed_metal.bmp",
            Self::Weave => "weave.bmp",
            Self::Linen => "linen.bmp",
            Self::Wood => "wood.bmp",
            Self::RadialGradient => "radial_gradient.bmp",
            Self::SoftShadow => "soft_shadow.bmp",
        }
    }

    /// The generated texture.
    pub fn generate(self) -> ProceduralTexture {
        let rgb = match self {
            Self::BrushedMetal => brushed_metal_rgb,
            Self::Weave => weave_rgb,
            Self::Linen => linen_rgb,
            Self::Wood => wood_rgb,
            Self::RadialGradient => radial_gradient_rgb,
            Self::SoftShadow => soft_shadow_rgb,
        };
        ProceduralTexture {
            file_name: self.file_name(),
            bytes: bmp24(SIZE, SIZE, rgb),
        }
    }

    /// The texture as `SIZE`×`SIZE` RGBA8, for uploading straight to GL (the preview's
    /// studio environment never touches the disk).
    pub fn generate_rgba(self) -> (u32, u32, Vec<u8>) {
        let rgb = match self {
            Self::BrushedMetal => brushed_metal_rgb,
            Self::Weave => weave_rgb,
            Self::Linen => linen_rgb,
            Self::Wood => wood_rgb,
            Self::RadialGradient => radial_gradient_rgb,
            Self::SoftShadow => soft_shadow_rgb,
        };
        let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let [r, g, b] = rgb(x, y);
                pixels.extend_from_slice(&[r, g, b, 255]);
            }
        }
        (SIZE, SIZE, pixels)
    }
}

/// A deterministic 32-bit hash of a pixel coordinate and a seed.
fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(y.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(seed.wrapping_mul(0xC2B2_AE35));
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    h
}

/// White noise in `0.0..1.0`.
fn noise(x: u32, y: u32, seed: u32) -> f32 {
    (hash(x, y, seed) & 0xFFFF) as f32 / 65_535.0
}

/// A colour scaled by `factor`, clamped.
fn scale([r, g, b]: [f32; 3], factor: f32) -> [f32; 3] {
    [
        (r * factor).clamp(0.0, 1.0),
        (g * factor).clamp(0.0, 1.0),
        (b * factor).clamp(0.0, 1.0),
    ]
}

/// Brushed metal: a cool grey whose noise is elongated along X — the streaks a wire
/// brush leaves. The long horizontal correlation is the whole trick.
fn brushed_metal_rgb(x: u32, y: u32) -> [u8; 3] {
    let streak = (noise(x >> 6, y >> 3, 7) - 0.5) * 0.14;
    let grain = (noise(x >> 3, y >> 1, 11) - 0.5) * 0.10;
    let fine = (noise(x, y, 13) - 0.5) * 0.03;
    let value = (0.46 + streak + grain + fine).clamp(0.0, 1.0);
    to_u8([value * 0.98, value, value * 0.92])
}

/// Jute weave: alternating over-under warp and weft threads, with the shadow a thread
/// casts on the one beneath it.
fn weave_rgb(x: u32, y: u32) -> [u8; 3] {
    const THREAD: u32 = 16;
    let cell_x = x / THREAD;
    let cell_y = y / THREAD;
    let in_x = x % THREAD;
    let in_y = y % THREAD;

    // Even cells: the warp (horizontal) passes over; odd cells: the weft passes over.
    let over_horizontal = (cell_x + cell_y).is_multiple_of(2);
    let (band, band_start) = if over_horizontal {
        (in_y, 3)
    } else {
        (in_x, 3)
    };
    let is_thread = band < 6;
    let at_thread_edge = is_thread && (band < band_start + 1 || band >= band_start + 4);

    let base = [0.72, 0.62, 0.45];
    let mut colour = base;
    if is_thread {
        colour = scale(base, 0.72);
    }
    if at_thread_edge {
        colour = scale(colour, 0.82);
    }
    // A wisp of fibre noise so the weave does not look printed.
    let wobble = 1.0 + (noise(x >> 2, y >> 2, 17) - 0.5) * 0.10;
    to_u8(scale(colour, wobble))
}

/// Linen: a near-white canvas with fine speckled noise — the difference between a
/// fabric and a flat pastel is the per-pixel fuzz.
fn linen_rgb(x: u32, y: u32) -> [u8; 3] {
    let speckle = (noise(x, y, 19) - 0.5) * 0.05;
    let patch = (noise(x >> 5, y >> 5, 23) - 0.5) * 0.06;
    let value = (0.90 + speckle + patch).clamp(0.0, 1.0);
    to_u8([value * 1.0, value * 0.985, value * 0.93])
}

/// Wood: concentric growth rings around an off-centre heart, darker veins that wander
/// across the rings, and two cracks drawn as dark polylines.
fn wood_rgb(x: u32, y: u32) -> [u8; 3] {
    const HEART_X: f32 = 158.0;
    const HEART_Y: f32 = 108.0;
    let dx = x as f32 - HEART_X;
    let dy = y as f32 - HEART_Y;
    let distance = (dx * dx + dy * dy).sqrt();
    let angle = dy.atan2(dx);

    // Growth rings: a sine of the radius, slowed with distance so the early rings are
    // wider, exactly as a tree grows.
    let ring = (distance * 0.16 + (noise(x >> 4, y >> 4, 29) - 0.5) * 0.6).sin();
    let value = (0.58 - ring * 0.16).clamp(0.0, 1.0);

    // Veins: darker lines that follow the rings but wobble, so they read as grain and
    // not as more rings.
    let vein = ((distance + (angle * 8.0).sin() * 5.0) * 0.55).sin();
    let value = if vein > 0.86 { value * 0.68 } else { value };

    // Cracks: two short polylines, seeded, that cut across the rings.
    let value = if on_crack(x, y, 31) || on_crack(x, y, 37) {
        value * 0.22
    } else {
        value
    };

    to_u8(scale([0.60, 0.42, 0.26], value))
}

/// Whether `(x, y)` lies on the crack polyline seeded by `seed`.
fn on_crack(x: u32, y: u32, seed: u32) -> bool {
    let mut px = (hash(seed, 0, 1) % SIZE) as f32;
    let mut py = (hash(seed, 1, 1) % SIZE) as f32;
    let px_f = x as f32;
    let py_f = y as f32;
    for step in 0..9 {
        let angle = noise(step as u32, seed, 41) * std::f32::consts::TAU;
        let length = 8.0 + noise(seed, step as u32, 43) * 14.0;
        let (nx, ny) = (px + angle.cos() * length, py + angle.sin() * length);
        if segment_distance(px, py, nx, ny, px_f, py_f) < 1.4 {
            return true;
        }
        (px, py) = (nx, ny);
    }
    false
}

/// Distance from `(x, y)` to the segment `(ax, ay) → (bx, by)`.
fn segment_distance(ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared < 1e-6 {
        0.0
    } else {
        (((x - ax) * dx + (y - ay) * dy) / length_squared).clamp(0.0, 1.0)
    };
    let (px, py) = (ax + t * dx, ay + t * dy);
    ((x - px) * (x - px) + (y - py) * (y - py)).sqrt()
}

/// A radial studio backdrop: bright at the centre, falling to a dark rim, so the
/// showcase object reads against a gradient instead of a flat clear colour.
fn radial_gradient_rgb(x: u32, y: u32) -> [u8; 3] {
    let centre = SIZE as f32 * 0.5;
    let dx = x as f32 - centre;
    let dy = y as f32 - centre;
    let d = (dx * dx + dy * dy).sqrt() / (SIZE as f32 * 0.72);
    let value = (1.0 - d * d * 0.86).clamp(0.0, 1.0);
    to_u8([0.90 * value, 0.93 * value, 0.98 * value])
}

/// A soft contact shadow: black at the centre, fading to white at the rim. Drawn on a
/// floor plane whose material colour tints the texture, white shows the floor itself
/// and black is the shadow — no alpha needed.
fn soft_shadow_rgb(x: u32, y: u32) -> [u8; 3] {
    let centre = SIZE as f32 * 0.5;
    let dx = x as f32 - centre;
    let dy = y as f32 - centre;
    let d = (dx * dx + dy * dy).sqrt() / (SIZE as f32 * 0.5);
    // Smoothstep: a hard-edged disc would read as a sticker, not a shadow.
    let t = (d * 2.0).clamp(0.0, 1.0);
    let value = t * t * (3.0 - 2.0 * t);
    to_u8([value, value, value])
}

fn to_u8([r, g, b]: [f32; 3]) -> [u8; 3] {
    [
        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

/// Encodes an RGB texture (row-major, top-down) as a 24-bit BMP.
///
/// BMP stores rows bottom-up with each row padded to a 4-byte boundary; the header is
/// the two standard structures (14-byte file header + 40-byte DIB).
pub fn bmp24(width: u32, height: u32, rgb: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let row_stride = (width * 3 + 3) & !3;
    let image_size = row_stride * height;
    let file_size = 54 + image_size;
    let mut bytes = Vec::with_capacity(file_size as usize);

    // File header.
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&file_size.to_le_bytes());
    bytes.extend_from_slice(&[0u8; 4]);
    bytes.extend_from_slice(&54u32.to_le_bytes());
    // DIB header (BITMAPINFOHEADER).
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&24u16.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&image_size.to_le_bytes());
    bytes.extend_from_slice(&2835u32.to_le_bytes());
    bytes.extend_from_slice(&2835u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());

    // Pixels, bottom row first, BGR.
    for row in (0..height).rev() {
        let row_start = bytes.len();
        for column in 0..width {
            let [r, g, b] = rgb(column, row);
            bytes.extend_from_slice(&[b, g, r]);
        }
        let written = bytes.len() - row_start;
        bytes.resize(row_start + row_stride as usize, 0);
        debug_assert_eq!(written as u32, width * 3);
    }

    debug_assert_eq!(bytes.len(), file_size as usize);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_generates_a_full_size_bmp() {
        for preset in [
            Preset::BrushedMetal,
            Preset::Weave,
            Preset::Linen,
            Preset::Wood,
            Preset::RadialGradient,
            Preset::SoftShadow,
        ] {
            let texture = preset.generate();
            assert!(texture.bytes.starts_with(b"BM"), "{}", texture.file_name);
            let size = u32::from_le_bytes(texture.bytes[2..6].try_into().expect("size"));
            let expected = 54 + ((SIZE * 3 + 3) & !3) * SIZE;
            assert_eq!(size, expected, "{}", texture.file_name);
        }
    }

    #[test]
    fn generation_is_deterministic() {
        for preset in Preset::ALL {
            assert_eq!(preset.generate(), preset.generate(), "{preset:?}");
        }
    }

    #[test]
    fn the_presets_are_distinct_images() {
        // Two presets producing the same pixels would be one material pretending to be
        // two. Compare the first few rows.
        let mut seen = Vec::new();
        for preset in Preset::ALL {
            let bytes = preset.generate().bytes;
            let head = bytes[54..54 + 512].to_vec();
            assert!(
                !seen.contains(&head),
                "{preset:?} duplicates another preset"
            );
            seen.push(head);
        }
    }

    #[test]
    fn the_shadow_is_dark_inside_and_white_at_the_rim() {
        let centre = SIZE / 2;
        let rgb = |x: u32, y: u32| soft_shadow_rgb(x, y);
        let inside = rgb(centre, centre);
        assert!(inside[0] < 24, "the centre is the shadow: {inside:?}");
        let rim = rgb(0, centre);
        assert!(rim[0] > 240, "the rim fades to the floor colour: {rim:?}");
    }

    #[test]
    fn the_backdrop_is_bright_at_the_centre_and_dark_at_the_rim() {
        let centre = SIZE / 2;
        assert!(radial_gradient_rgb(centre, centre)[0] > 180);
        assert!(radial_gradient_rgb(0, 0)[0] < 60);
    }
}
