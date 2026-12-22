//! Reading, resizing and writing images.

use std::io::Cursor;
use std::path::Path;

use fast_image_resize as fir;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, RgbImage};

use crate::job::Rect;
use crate::{Error, Format, Result};

/// 8 bits per channel, RGB or RGBA, turned the way the camera meant it.
pub(crate) struct Picture {
    pub image: DynamicImage,
    pub icc: Option<Vec<u8>>,
}

fn reader(path: &Path) -> Result<ImageReader<std::io::BufReader<std::fs::File>>> {
    if !path.is_file() {
        return Err(Error::SourceMissing);
    }
    let opened = ImageReader::open(path).and_then(ImageReader::with_guessed_format);
    let mut reader = opened.map_err(|_| Error::SourceUnreadable)?;
    // An x4 result is far beyond the default memory limit of the decoder.
    reader.no_limits();
    Ok(reader)
}

pub(crate) fn read(path: &Path) -> Result<Picture> {
    let mut decoder = reader(path)?.into_decoder().map_err(|_| Error::SourceUnreadable)?;
    // A CMYK profile would be wrong on the decoded RGB pixels.
    let icc = decoder.icc_profile().ok().flatten().filter(|p| p.get(16..20) == Some(b"RGB "));
    let orientation = decoder.orientation().map_err(|_| Error::SourceUnreadable)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| Error::SourceUnreadable)?;
    image.apply_orientation(orientation);
    let image = match image {
        DynamicImage::ImageRgb8(_) | DynamicImage::ImageRgba8(_) => image,
        other if other.color().has_alpha() => DynamicImage::ImageRgba8(other.into_rgba8()),
        other => DynamicImage::ImageRgb8(other.into_rgb8()),
    };
    if image.width() == 0 || image.height() == 0 {
        return Err(Error::SourceUnreadable);
    }
    Ok(Picture { image, icc })
}

/// Size as shown, from the file header alone.
pub(crate) fn size(path: &Path) -> Result<(u32, u32)> {
    use image::metadata::Orientation as O;
    let mut decoder = reader(path)?.into_decoder().map_err(|_| Error::SourceUnreadable)?;
    let (w, h) = decoder.dimensions();
    Ok(match decoder.orientation() {
        Ok(O::Rotate90 | O::Rotate270 | O::Rotate90FlipH | O::Rotate270FlipH) => (h, w),
        _ => (w, h),
    })
}

/// Lanczos resize of the `crop` part to exactly `to`.
pub(crate) fn resize(image: &DynamicImage, crop: Rect, to: (u32, u32)) -> Result<DynamicImage> {
    let (x, y, w, h) = crop;
    if (w, h) == to {
        return Ok(image.crop_imm(x, y, w, h));
    }
    let mut out = DynamicImage::new(to.0, to.1, image.color());
    let options = fir::ResizeOptions::new()
        .resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Lanczos3))
        .crop(f64::from(x), f64::from(y), f64::from(w), f64::from(h));
    fir::Resizer::new().resize(image, &mut out, &options).map_err(|_| Error::BadSettings)?;
    Ok(out)
}

/// Shrinks to fit into `max` × `max`; never enlarges.
pub(crate) fn fit(image: &DynamicImage, max: u32) -> Result<DynamicImage> {
    let (w, h) = (image.width(), image.height());
    let scale = (f64::from(max) / f64::from(w.max(h))).min(1.0);
    let side = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    resize(image, (0, 0, w, h), (side(w), side(h)))
}

/// JPEG has no transparency: the image goes on white.
fn on_white(image: &DynamicImage) -> std::borrow::Cow<'_, RgbImage> {
    match image {
        DynamicImage::ImageRgb8(rgb) => std::borrow::Cow::Borrowed(rgb),
        other => {
            let rgba = other.to_rgba8();
            let mut out = RgbImage::new(rgba.width(), rgba.height());
            for (to, from) in out.pixels_mut().zip(rgba.pixels()) {
                let alpha = u32::from(from[3]);
                for i in 0..3 {
                    to[i] = ((u32::from(from[i]) * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
                }
            }
            std::borrow::Cow::Owned(out)
        }
    }
}

pub(crate) fn encode(picture: &Picture, format: Format, quality: u8) -> Result<Vec<u8>> {
    let image = &picture.image;
    if image.width().max(image.height()) > format.max_side() {
        return Err(Error::TooLargeForFormat);
    }
    let mut out = Cursor::new(Vec::new());
    let written = match format {
        Format::Png => {
            let mut encoder = PngEncoder::new(&mut out);
            if let Some(icc) = &picture.icc {
                let _ = encoder.set_icc_profile(icc.clone());
            }
            image.write_with_encoder(encoder)
        }
        Format::Jpeg => {
            let mut encoder = JpegEncoder::new_with_quality(&mut out, quality);
            if let Some(icc) = &picture.icc {
                let _ = encoder.set_icc_profile(icc.clone());
            }
            on_white(image).write_with_encoder(encoder)
        }
        Format::Webp => {
            let (w, h) = (image.width(), image.height());
            let encoder = match image {
                DynamicImage::ImageRgba8(rgba) => webp::Encoder::from_rgba(rgba, w, h),
                DynamicImage::ImageRgb8(rgb) => webp::Encoder::from_rgb(rgb, w, h),
                _ => return Err(Error::WriteFailed),
            };
            return encoder.encode_simple(false, f32::from(quality)).map(|m| m.to_vec()).map_err(|_| Error::WriteFailed);
        }
    };
    written.map_err(|_| Error::WriteFailed)?;
    Ok(out.into_inner())
}
