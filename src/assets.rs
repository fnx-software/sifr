//! Local raster assets. Bound compressed bytes and decoded pixels before decoding.
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use tiny_skia::{IntSize, Pixmap};
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PIXELS: u64 = 16_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind { Png, Jpeg }

impl ImageKind {
    pub(crate) fn media_type(self) -> &'static str {
        match self { Self::Png => "image/png", Self::Jpeg => "image/jpeg" }
    }
    pub(crate) fn extension(self) -> &'static str {
        match self { Self::Png => "png", Self::Jpeg => "jpg" }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RasterAsset {
    pub bytes: Arc<[u8]>,
    pub kind: ImageKind,
    pub width: u32,
    pub height: u32,
}

fn check_size(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err("Image dimensions exceed the supported pixel limit".into());
    }
    Ok(())
}

pub(crate) fn read_asset(path: &Path) -> Result<RasterAsset, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Cannot read image {}: {e}", path.display()))?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err(format!("Image is not a regular file or exceeds 32 MiB: {}", path.display()));
    }
    let mut bytes = Vec::new();
    File::open(path).map_err(|e| e.to_string())?.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES { return Err("Image exceeds 32 MiB".into()); }
    let (kind, width, height) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        if bytes.len() < 24 || &bytes[12..16] != b"IHDR" {
            return Err("Invalid PNG header".into());
        }
        let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        check_size(w, h)?;
        (ImageKind::Png, w, h)
    } else if bytes.starts_with(b"\xff\xd8") {
        let mut decoder = JpegDecoder::new(ZCursor::new(bytes.as_slice()));
        decoder.decode_headers().map_err(|e| format!("Invalid JPEG: {e:?}"))?;
        let (w, h) = decoder.dimensions().ok_or("JPEG has no dimensions")?;
        let w = u32::try_from(w).map_err(|_| "Invalid JPEG width")?;
        let h = u32::try_from(h).map_err(|_| "Invalid JPEG height")?;
        check_size(w, h)?;
        (ImageKind::Jpeg, w, h)
    } else {
        return Err("Only local PNG and JPEG images are supported".into());
    };
    let asset = RasterAsset { bytes: bytes.into(), kind, width, height };
    // Validate actual pixels for all exporters, not just file signatures.
    let _ = asset.pixmap()?;
    Ok(asset)
}

impl RasterAsset {
    pub(crate) fn pixmap(&self) -> Result<Pixmap, String> {
        match self.kind {
            ImageKind::Png => Pixmap::decode_png(&self.bytes).map_err(|e| format!("Invalid PNG: {e}")),
            ImageKind::Jpeg => {
                let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
                let mut decoder = JpegDecoder::new_with_options(ZCursor::new(self.bytes.as_ref()), options);
                let rgb = decoder.decode().map_err(|e| format!("Invalid JPEG: {e:?}"))?;
                let count = self.width as usize * self.height as usize;
                if rgb.len() != count * 3 {
                    return Err("Unsupported JPEG color conversion".into());
                }
                let mut rgba = Vec::with_capacity(count * 4);
                for pixel in rgb.chunks_exact(3) {
                    rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
                }
                let size = IntSize::from_wh(self.width, self.height).ok_or("Invalid image dimensions")?;
                Pixmap::from_vec(rgba, size).ok_or_else(|| "Unable to create JPEG pixmap".into())
            }
        }
    }
}


/// Fit a raster to a box by cropping, never by stretching.
pub(crate) fn cover_geometry(asset: &RasterAsset, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let scale = (w / asset.width as f32).max(h / asset.height as f32);
    let width = asset.width as f32 * scale;
    let height = asset.height as f32 * scale;
    (x + (w - width) / 2.0, y + (h - height) / 2.0, width, height)
}
