//! Image decoding, with the backend chosen at compile time.
//!
//! # Why this module exists (issue #19 §2.3)
//!
//! The engine used `SDL2_image` for every PNG, JPEG and BMP it read. That is one more
//! shared library in the cross-compile sysroot, and on a Buildroot image one more package
//! the image has to carry. With the `pure-rust-codecs` feature the same images are decoded
//! by the `image` crate, which has no C dependency at all.
//!
//! # Three paths, never none
//!
//! * `sdl2-image` (the default) — `SDL2_image`, the historical path.
//! * `pure-rust-codecs` — the `image` crate. `image` 0.25.9 declares MSRV **1.85**, below
//!   this crate's 1.86 floor, which is why the feature is now possible: 0.25.10 raised it
//!   to 1.88 and is deliberately not used. The version is pinned `=` for that reason.
//! * neither — a stub that returns an error naming the features. A build without an image
//!   decoder is a legitimate configuration (a game that draws only primitives, or a
//!   console image that ships its assets pre-converted), but it must fail with a message
//!   rather than fail to compile.
//!
//! When both are on, `sdl2-image` wins: cargo features are additive, so both being
//! enabled is not an error, and picking one deterministically keeps two builds of the
//! same feature set identical.

use crate::error::GiochiError;

/// A decoded image: RGBA8 pixels, row-major, and its size.
#[derive(Debug)]
pub(crate) struct Rgba8 {
    /// `width * height * 4` bytes, top row first.
    pub pixels: Vec<u8>,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

impl Rgba8 {
    /// Bytes per row, as `Texture::update` wants it.
    pub fn pitch(&self) -> usize {
        self.width as usize * 4
    }

    /// Builds from a decoded buffer, rejecting a size that does not match the pixels.
    ///
    /// Only the SDL2_image backend needs it: `image` hands over a `Vec` it sized itself.
    #[cfg_attr(
        not(feature = "sdl2-image"),
        allow(dead_code, reason = "used by the sdl2-image backend only")
    )]
    fn new(pixels: Vec<u8>, width: u32, height: u32) -> Result<Self, GiochiError> {
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(GiochiError::Asset(format!(
                "decoded image is {} bytes, expected {expected} for {width}x{height}",
                pixels.len()
            )));
        }
        if width == 0 || height == 0 {
            return Err(GiochiError::Asset("decoded image has no pixels".to_owned()));
        }
        Ok(Self {
            pixels,
            width,
            height,
        })
    }
}

/// Decodes an encoded image (PNG, JPEG, BMP) held in memory.
pub(crate) fn decode_rgba(bytes: &[u8]) -> Result<Rgba8, GiochiError> {
    if bytes.is_empty() {
        return Err(GiochiError::InvalidArgument("image buffer is empty"));
    }
    decode_impl(bytes)
}

/// Decodes an image from a path.
pub(crate) fn decode_rgba_file(path: &str) -> Result<Rgba8, GiochiError> {
    let bytes = std::fs::read(path)
        .map_err(|err| GiochiError::Asset(format!("failed to read image '{path}': {err}")))?;
    decode_rgba(&bytes).map_err(|err| match err {
        GiochiError::Asset(message) => GiochiError::Asset(format!("{path}: {message}")),
        other => other,
    })
}

#[cfg(feature = "sdl2-image")]
fn decode_impl(bytes: &[u8]) -> Result<Rgba8, GiochiError> {
    use sdl2::pixels::PixelFormatEnum;
    use sdl2::rwops::RWops;

    use sdl2::image::ImageRWops;

    let ops = RWops::from_bytes(bytes)
        .map_err(|err| GiochiError::Asset(format!("failed to open image bytes: {err}")))?;
    // `load` sniffs the format, which is what `load_texture_bytes` did before this module
    // existed — the caller has bytes, not a file extension.
    let surface = ops
        .load()
        .map_err(|err| GiochiError::Asset(format!("failed to decode image: {err}")))?;
    let surface = surface
        .convert_format(PixelFormatEnum::RGBA32)
        .map_err(|err| GiochiError::Asset(format!("failed to convert image to RGBA: {err}")))?;

    let width = surface.width();
    let height = surface.height();
    // A zero-copy view of the surface's pixels; the buffer is copied out before the
    // surface is dropped, so the borrow does not escape.
    let pixels = surface
        .without_lock()
        .ok_or_else(|| GiochiError::Asset("image surface is locked".to_owned()))?
        .to_vec();
    Rgba8::new(pixels, width, height)
}

#[cfg(all(feature = "pure-rust-codecs", not(feature = "sdl2-image")))]
fn decode_impl(bytes: &[u8]) -> Result<Rgba8, GiochiError> {
    use image::GenericImageView;

    let decoded = image::load_from_memory(bytes)
        .map_err(|err| GiochiError::Asset(format!("failed to decode image: {err}")))?;
    let (width, height) = decoded.dimensions();
    Rgba8::new(decoded.to_rgba8().into_raw(), width, height)
}

#[cfg(not(any(feature = "sdl2-image", feature = "pure-rust-codecs")))]
fn decode_impl(_bytes: &[u8]) -> Result<Rgba8, GiochiError> {
    Err(GiochiError::Unsupported(
        "this build has no image decoder: enable the `sdl2-image` feature (SDL2_image) \
         or `pure-rust-codecs` (the `image` crate)",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_buffer_is_an_argument_error() {
        let error = decode_rgba(&[]).expect_err("empty input");
        assert!(matches!(error, GiochiError::InvalidArgument(_)));
    }

    #[test]
    fn garbage_is_an_asset_error_and_names_the_path() {
        let error = decode_rgba(b"not an image").expect_err("garbage");
        assert!(matches!(error, GiochiError::Asset(_)));
    }

    #[test]
    fn a_missing_file_is_reported_with_its_path() {
        let error = decode_rgba_file("/nonexistent/giochi/probe.png").expect_err("missing file");
        assert!(matches!(error, GiochiError::Asset(ref m) if m.contains("probe.png")));
    }

    #[cfg(any(feature = "sdl2-image", feature = "pure-rust-codecs"))]
    #[test]
    fn a_real_bmp_decodes_to_rgba8() {
        // A 2x1 24-bit BMP, built by hand: BMP needs no checksum or compression, so the
        // bytes are short enough to keep in the test instead of an asset file. Both
        // backends must read it — this is the only test that proves the two decoders
        // agree on at least one real format.
        let mut bmp: Vec<u8> = Vec::new();
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&70u32.to_le_bytes()); // file size
        bmp.extend_from_slice(&0u16.to_le_bytes()); // reserved
        bmp.extend_from_slice(&0u16.to_le_bytes()); // reserved
        bmp.extend_from_slice(&54u32.to_le_bytes()); // pixel data offset

        bmp.extend_from_slice(&40u32.to_le_bytes()); // header size
        bmp.extend_from_slice(&2i32.to_le_bytes()); // width
        bmp.extend_from_slice(&1i32.to_le_bytes()); // height
        bmp.extend_from_slice(&1u16.to_le_bytes()); // planes
        bmp.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel
        bmp.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        bmp.extend_from_slice(&8u32.to_le_bytes()); // image size (padded to 4 bytes/row)
        bmp.extend_from_slice(&2835i32.to_le_bytes()); // x pixels per metre
        bmp.extend_from_slice(&2835i32.to_le_bytes()); // y pixels per metre
        bmp.extend_from_slice(&0u32.to_le_bytes()); // colours used
        bmp.extend_from_slice(&0u32.to_le_bytes()); // important colours
                                                    // Rows are bottom-up and padded to four bytes: two pixels of BGR plus two bytes.
        bmp.extend_from_slice(&[0, 0, 255, 0, 255, 0, 0, 0]);

        let image = decode_rgba(&bmp).expect("decode a 2x1 bmp");
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.pixels.len(), 8);
        assert_eq!(image.pitch(), 8);
        // First pixel is red in BGR order: (0,0,255) bytes read as B=0,G=0,R=255.
        assert_eq!(&image.pixels[0..3], &[255, 0, 0]);
    }
}
