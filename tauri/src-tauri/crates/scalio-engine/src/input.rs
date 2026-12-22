//! What the user picked or dropped: files and folders.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use serde::Serialize;

use crate::{pictures, Error, Result};

pub const EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff"];

pub fn is_image(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.iter().any(|known| e.eq_ignore_ascii_case(known)))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    pub path: PathBuf,
    pub name: String,
    pub bytes: u64,
    /// 0 × 0 when the header could not be read; the job then reports the real reason.
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collected {
    pub images: Vec<ImageInfo>,
    /// Files that were given directly but are not images we can read, or no longer exist.
    pub skipped: usize,
    /// Folders without an image directly inside.
    pub empty_folders: usize,
}

/// Files as given; a folder stands for the images directly inside it, not in its subfolders.
pub fn collect(paths: &[PathBuf]) -> Collected {
    let mut found = Collected::default();
    let add = |found: &mut Collected, path: PathBuf| {
        if !found.images.iter().any(|known| known.path == path) {
            found.images.push(describe(path));
        }
    };
    for path in paths {
        if path.is_dir() {
            let mut inside: Vec<PathBuf> = fs::read_dir(path)
                .map(|entries| entries.flatten().map(|e| e.path()).filter(|p| is_image(p) && p.is_file()).collect())
                .unwrap_or_default();
            inside.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
            if inside.is_empty() {
                found.empty_folders += 1;
            }
            inside.into_iter().for_each(|p| add(&mut found, p));
        } else if is_image(path) && path.is_file() {
            add(&mut found, path.clone());
        } else {
            found.skipped += 1;
        }
    }
    found
}

fn describe(path: PathBuf) -> ImageInfo {
    let (width, height) = pictures::size(&path).unwrap_or_default();
    ImageInfo {
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        bytes: fs::metadata(&path).map_or(0, |m| m.len()),
        width,
        height,
        path,
    }
}

/// A small JPEG for the list.
pub fn thumbnail(path: &Path, max: u32) -> Result<Vec<u8>> {
    if !is_image(path) {
        return Err(Error::SourceUnreadable);
    }
    let picture = pictures::read(path)?;
    let small = pictures::Picture { image: pictures::fit(&picture.image, max)?, icc: picture.icc };
    pictures::encode(&small, crate::Format::Jpeg, 72)
}

/// Pixels for the screen, as PNG when small and as a very good JPEG otherwise.
pub(crate) fn for_screen(image: &image::DynamicImage) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    image.to_rgb8().write_with_encoder(JpegEncoder::new_with_quality(&mut out, 92)).map_err(|_| Error::WriteFailed)?;
    Ok(out.into_inner())
}
