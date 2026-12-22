//! One image from source to saved result.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use image::{DynamicImage, GenericImage, GenericImageView};

use crate::pictures::{self, Picture};
use crate::runner::{Run, ENGINE_SCALE, SMALLEST_SIDE};
use crate::{Cancel, EngineFiles, Error, Format, JobSpec, Reporter, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
}

/// Enlarges `source` as `spec` asks and saves the result next to it under a free name. `work` is an own folder for
/// temporary files; it is removed at the end.
pub fn upscale(engine: &EngineFiles, source: &Path, spec: &JobSpec, work: &Path, cancel: &Cancel, reporter: &dyn Reporter) -> Result<Finished> {
    let result = fs::create_dir_all(work)
        .map_err(|_| Error::WriteFailed)
        .and_then(|()| run(engine, source, spec, work, cancel, reporter));
    let _ = fs::remove_dir_all(work);
    result
}

fn run(engine: &EngineFiles, source: &Path, spec: &JobSpec, work: &Path, cancel: &Cancel, reporter: &dyn Reporter) -> Result<Finished> {
    spec.check()?;
    let Picture { image, icc } = pictures::read(source)?;
    let (width, height) = (image.width(), image.height());
    let target = spec.output_size(width, height);
    // Better now than after minutes of work.
    if target.0.max(target.1) > spec.format.max_side() {
        return Err(Error::TooLargeForFormat);
    }

    // The engine gets a plain PNG: it ignores the EXIF rotation and cannot read every format we accept.
    let (input, output) = (work.join("in.png"), work.join("out.png"));
    let image = pad(image);
    let (padded_width, padded_height) = (image.width(), image.height());
    let plain = pictures::encode(&Picture { image, icc: None }, Format::Png, 100)?;
    fs::write(&input, plain).map_err(|_| Error::WriteFailed)?;
    cancel.check()?;
    Run { engine, model: spec.model, input: &input, output: &output, cancel, reporter, limit: None }.enlarge(padded_width, padded_height)?;

    let enlarged = pictures::read(&output).map_err(|_| Error::EngineFailed)?.image;
    let (w, h) = (enlarged.width(), enlarged.height());
    if (Some(w), Some(h)) != (padded_width.checked_mul(ENGINE_SCALE), padded_height.checked_mul(ENGINE_SCALE)) {
        return Err(Error::EngineFailed);
    }
    let (w, h) = (width * ENGINE_SCALE, height * ENGINE_SCALE);
    let enlarged = if (width, height) == (padded_width, padded_height) { enlarged } else { enlarged.crop_imm(0, 0, w, h) };
    cancel.check()?;
    let image = pictures::resize(&enlarged, spec.crop(w, h), target)?;
    drop(enlarged);
    let bytes = pictures::encode(&Picture { image, icc }, spec.format, spec.quality)?;
    cancel.check()?;
    let path = save_beside(source, spec.format.extension(), &bytes)?;
    Ok(Finished { path, width: target.0, height: target.1 })
}

/// The engine never ends with images of a few pixels. Those get more of their last column and row; the result is cut
/// back to the image.
fn pad(image: DynamicImage) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    if width.min(height) >= SMALLEST_SIDE {
        return image;
    }
    let mut padded = DynamicImage::new(width.max(SMALLEST_SIDE), height.max(SMALLEST_SIDE), image.color());
    for y in 0..padded.height() {
        for x in 0..padded.width() {
            padded.put_pixel(x, y, image.get_pixel(x.min(width - 1), y.min(height - 1)));
        }
    }
    padded
}

/// `photo.png`, else `photo-1.png`, `photo-2.png` … A file that exists is never opened for writing.
fn save_beside(source: &Path, extension: &str, bytes: &[u8]) -> Result<PathBuf> {
    let folder = source.parent().ok_or(Error::WriteFailed)?;
    let stem = source.file_stem().ok_or(Error::WriteFailed)?;
    for number in 0..100_000u32 {
        let mut name = stem.to_owned();
        if number > 0 {
            name.push(format!("-{number}"));
        }
        name.push(format!(".{extension}"));
        let path = folder.join(name);
        let mut file = match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            // Windows answers "access denied" when a folder has that name.
            Err(_) if path.exists() => continue,
            Err(_) => return Err(Error::WriteFailed),
        };
        if file.write_all(bytes).and_then(|()| file.sync_all()).is_err() {
            drop(file);
            // Ours, and only half written.
            let _ = fs::remove_file(&path);
            return Err(Error::WriteFailed);
        }
        return Ok(path);
    }
    Err(Error::WriteFailed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_never_replaces_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("my.photo.png");
        fs::write(&source, "original").unwrap();
        fs::create_dir(dir.path().join("my.photo-1.png")).unwrap();
        let first = save_beside(&source, "png", b"a").unwrap();
        let second = save_beside(&source, "png", b"b").unwrap();
        let jpeg = save_beside(&source, "jpg", b"c").unwrap();
        assert_eq!(first.file_name().unwrap(), "my.photo-2.png");
        assert_eq!(second.file_name().unwrap(), "my.photo-3.png");
        assert_eq!(jpeg.file_name().unwrap(), "my.photo.jpg");
        assert_eq!(fs::read(&source).unwrap(), b"original");
    }
}
