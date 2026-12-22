//! What the user asked for.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Model {
    Photo,
    /// Drawings, anime and logos.
    Drawing,
}

impl Model {
    pub const ALL: [Self; 2] = [Self::Photo, Self::Drawing];

    /// File stem of the `.param` and `.bin` files.
    pub fn file_stem(self) -> &'static str {
        match self {
            Self::Photo => "realesrgan-x4plus",
            Self::Drawing => "realesrgan-x4plus-anime",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Png,
    Jpeg,
    Webp,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }

    /// Longest side the file format can hold.
    pub(crate) fn max_side(self) -> u32 {
        match self {
            Self::Png => i32::MAX as u32,
            Self::Jpeg => 65_535,
            Self::Webp => 16_383,
        }
    }
}

/// Ready-made web sizes: centre crop to the shape, then exact pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    Hero,
    Card,
    Instagram,
    OpenGraph,
}

impl Preset {
    pub fn pixels(self) -> (u32, u32) {
        match self {
            Self::Hero => (2560, 1440),
            Self::Card => (1200, 800),
            Self::Instagram => (1080, 1350),
            Self::OpenGraph => (1200, 630),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Size {
    Scale { factor: u32 },
    Width { pixels: u32 },
    Preset { preset: Preset },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSpec {
    pub model: Model,
    pub size: Size,
    pub format: Format,
    /// 1–100; JPEG and WebP only.
    pub quality: u8,
}

/// A cut out of the image: x, y, width, height.
pub(crate) type Rect = (u32, u32, u32, u32);

impl JobSpec {
    pub fn check(&self) -> Result<()> {
        let size_ok = match self.size {
            Size::Scale { factor } => (2..=4).contains(&factor),
            Size::Width { pixels } => (16..=65_535).contains(&pixels),
            Size::Preset { .. } => true,
        };
        if size_ok && (1..=100).contains(&self.quality) { Ok(()) } else { Err(Error::BadSettings) }
    }

    /// Final size in pixels for a source of `width` × `height`.
    pub fn output_size(&self, width: u32, height: u32) -> (u32, u32) {
        match self.size {
            Size::Scale { factor } => (width.saturating_mul(factor), height.saturating_mul(factor)),
            Size::Width { pixels } => {
                let high = f64::from(height) * f64::from(pixels) / f64::from(width.max(1));
                (pixels, (high.round() as u32).max(1))
            }
            Size::Preset { preset } => preset.pixels(),
        }
    }

    /// The part of a `width` × `height` image that is kept.
    pub(crate) fn crop(&self, width: u32, height: u32) -> Rect {
        let Size::Preset { preset } = self.size else { return (0, 0, width, height) };
        let (pw, ph) = preset.pixels();
        let aspect = f64::from(pw) / f64::from(ph);
        if f64::from(width) / f64::from(height) > aspect {
            let w = ((f64::from(height) * aspect).round() as u32).clamp(1, width);
            ((width - w) / 2, 0, w, height)
        } else {
            let h = ((f64::from(width) / aspect).round() as u32).clamp(1, height);
            (0, (height - h) / 2, width, h)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(size: Size) -> JobSpec {
        JobSpec { model: Model::Photo, size, format: Format::Png, quality: 90 }
    }

    #[test]
    fn output_sizes_are_exact() {
        assert_eq!(spec(Size::Scale { factor: 3 }).output_size(101, 57), (303, 171));
        assert_eq!(spec(Size::Width { pixels: 150 }).output_size(100, 80), (150, 120));
        assert_eq!(spec(Size::Width { pixels: 16 }).output_size(5000, 10), (16, 1));
        assert_eq!(spec(Size::Preset { preset: Preset::OpenGraph }).output_size(10, 10), (1200, 630));
    }

    #[test]
    fn presets_crop_around_the_centre() {
        let card = spec(Size::Preset { preset: Preset::Card });
        assert_eq!(card.crop(400, 200), (50, 0, 300, 200)); // wider: the sides go
        assert_eq!(card.crop(300, 400), (0, 100, 300, 200)); // taller: top and bottom go
        assert_eq!(card.crop(1, 1000), (0, 499, 1, 1));
        assert_eq!(spec(Size::Scale { factor: 2 }).crop(7, 9), (0, 0, 7, 9));
    }

    #[test]
    fn impossible_settings_are_refused() {
        for size in [Size::Scale { factor: 1 }, Size::Scale { factor: 5 }, Size::Width { pixels: 0 }, Size::Width { pixels: 15 }] {
            assert_eq!(spec(size).check(), Err(Error::BadSettings));
        }
        assert!(JobSpec { quality: 0, ..spec(Size::Scale { factor: 2 }) }.check().is_err());
        assert!(spec(Size::Scale { factor: 4 }).check().is_ok());
    }

    #[test]
    fn the_ui_format_is_stable() {
        let json = r#"{"model":"photo","size":{"kind":"preset","preset":"openGraph"},"format":"webp","quality":80}"#;
        let spec: JobSpec = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&spec).unwrap(), json);
    }
}
