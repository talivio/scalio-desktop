//! Runs `realesrgan-ncnn-vulkan` as a separate process.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{EngineFiles, Error, Model, Result};

/// The models are x4 models. The engine accepts `-s 2` and `-s 3` with them but then writes a broken image, so it
/// always runs at x4 and smaller sizes are resampled from that.
pub const ENGINE_SCALE: u32 = 4;
/// The engine hangs on images smaller than its own 10 pixel margin.
pub(crate) const SMALLEST_SIDE: u32 = 32;
/// Building the shaders takes up to half a minute the first time.
const PROBE_LIMIT: Duration = Duration::from_secs(180);
const SMALLEST_TILE: u32 = 32;
const KEPT_OUTPUT: usize = 16 * 1024;

#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() { Err(Error::Cancelled) } else { Ok(()) }
    }
}

/// Where progress (0–100) and log lines go. Log lines never contain a path.
pub trait Reporter: Sync {
    fn progress(&self, _percent: f32) {}
    fn log(&self, _line: &str) {}
}

impl Reporter for () {}

/// Tile size to start with; `None` leaves the choice to the engine.
fn first_tile(width: u32, height: u32) -> Option<u32> {
    match width.max(height) {
        8001.. => Some(200),
        4001.. => Some(400),
        _ => None,
    }
}

fn smaller_tile(tile: Option<u32>) -> u32 {
    match tile {
        None => 400,
        Some(201..) => 200,
        Some(101..) => 100,
        Some(n) => SMALLEST_TILE.max(n / 2),
    }
}

fn is_out_of_memory(output: &str) -> bool {
    ["out of memory", "outofmemory", "vkallocatememory", "cudamalloc", "failed to allocate"].iter().any(|s| output.contains(s))
}

fn has_no_gpu(output: &str) -> bool {
    ["vkcreateinstance", "invalid gpu device", "no vulkan", "vkenumeratephysicaldevices"].iter().any(|s| output.contains(s))
}

pub(crate) struct Run<'a> {
    pub engine: &'a EngineFiles,
    pub model: Model,
    pub input: &'a Path,
    pub output: &'a Path,
    pub cancel: &'a Cancel,
    pub reporter: &'a dyn Reporter,
    pub limit: Option<Duration>,
}

impl Run<'_> {
    /// Enlarges `input` (`width` × `height`) four times into `output`. One retry with smaller tiles when the graphics
    /// card runs out of memory.
    pub fn enlarge(&self, width: u32, height: u32) -> Result<()> {
        self.engine.check(self.model)?;
        let tile = first_tile(width, height);
        match self.once(tile) {
            Err(Error::OutOfMemory) => {
                let tile = smaller_tile(tile);
                self.reporter.log(&format!("Out of graphics memory; trying again with tiles of {tile}."));
                self.once(Some(tile))
            }
            other => other,
        }
    }

    fn once(&self, tile: Option<u32>) -> Result<()> {
        self.cancel.check()?;
        let mut command = Command::new(&self.engine.program);
        command
            .arg("-i").arg(self.input)
            .arg("-o").arg(self.output)
            .args(["-n", self.model.file_stem()])
            .arg("-m").arg(&self.engine.models)
            .args(["-s", &ENGINE_SCALE.to_string(), "-f", "png"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        if let Some(tile) = tile {
            command.args(["-t", &tile.to_string()]);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn().map_err(|_| Error::EngineFailed)?;
        let mut stderr = child.stderr.take().expect("stderr is piped");

        let (status, output) = std::thread::scope(|scope| {
            let reader = scope.spawn(move || {
                let (mut kept, mut line) = (String::new(), String::new());
                let mut buffer = [0; 4096];
                while let Ok(n @ 1..) = stderr.read(&mut buffer) {
                    for c in String::from_utf8_lossy(&buffer[..n]).chars() {
                        if !matches!(c, '\n' | '\r') {
                            line.push(c);
                            continue;
                        }
                        match line.trim().strip_suffix('%').and_then(|n| n.replace(',', ".").parse::<f32>().ok()) {
                            Some(percent) => self.reporter.progress(percent.clamp(0.0, 100.0)),
                            None if kept.len() < KEPT_OUTPUT => {
                                kept.push_str(&line);
                                kept.push('\n');
                            }
                            None => {}
                        }
                        line.clear();
                    }
                }
                kept.push_str(&line);
                kept
            });
            let start = Instant::now();
            let status = loop {
                if self.cancel.is_cancelled() || self.limit.is_some_and(|limit| start.elapsed() > limit) {
                    let _ = child.kill();
                }
                match child.try_wait() {
                    Ok(Some(status)) => break status.code(),
                    Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                    Err(_) => {
                        let _ = child.kill();
                        break None;
                    }
                }
            };
            (status, reader.join().unwrap_or_default())
        });
        self.cancel.check()?;

        // The exit code is not reliable; an image is what counts. After a failed allocation there can be one with
        // black tiles in it, so that is a failure either way.
        let lower = output.to_lowercase();
        if !is_out_of_memory(&lower) && std::fs::metadata(self.output).is_ok_and(|m| m.len() > 0) {
            return Ok(());
        }
        let error = if is_out_of_memory(&lower) {
            Error::OutOfMemory
        } else if has_no_gpu(&lower) {
            Error::NoGpu
        } else {
            Error::EngineFailed
        };
        self.reporter.log(&format!("The engine failed (exit code {status:?}): {}", self.without_paths(&output)));
        Err(error)
    }

    fn without_paths(&self, output: &str) -> String {
        let mut text = output.trim().replace('\n', " | ");
        for (path, name) in [
            (self.input, "<input>"),
            (self.output, "<output>"),
            (self.engine.models.as_path(), "<models>"),
            (self.engine.program.as_path(), "<engine>"),
        ] {
            text = text.replace(&path.display().to_string(), name);
        }
        text
    }
}

/// Enlarges a tiny image to find out whether the engine works on this computer. `folder` must be writable.
pub fn probe(engine: &EngineFiles, folder: &Path, reporter: &dyn Reporter) -> Result<()> {
    for model in Model::ALL {
        engine.check(model)?;
    }
    let folder = folder.join("probe");
    std::fs::create_dir_all(&folder).map_err(|_| Error::WriteFailed)?;
    let (input, output) = (folder.join("in.png"), folder.join("out.png"));
    let _ = std::fs::remove_file(&output);
    let result = image::RgbImage::from_pixel(SMALLEST_SIDE, SMALLEST_SIDE, image::Rgb([255; 3]))
        .save(&input)
        .map_err(|_| Error::WriteFailed)
        .and_then(|()| {
            Run { engine, model: Model::Photo, input: &input, output: &output, cancel: &Cancel::default(), reporter, limit: Some(PROBE_LIMIT) }.once(None)
        });
    let _ = std::fs::remove_dir_all(&folder);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_images_start_with_tiles_and_a_retry_uses_smaller_ones() {
        assert_eq!(first_tile(4000, 3000), None);
        assert_eq!(first_tile(3000, 4001), Some(400));
        assert_eq!(first_tile(8001, 10), Some(200));
        assert_eq!(smaller_tile(None), 400);
        assert_eq!(smaller_tile(Some(400)), 200);
        assert_eq!(smaller_tile(Some(200)), 100);
        assert_eq!(smaller_tile(Some(100)), 50);
        assert_eq!(smaller_tile(Some(40)), 32);
    }

    #[test]
    fn engine_output_tells_memory_and_device_problems_apart() {
        assert!(is_out_of_memory("vkallocatememory failed -2"));
        assert!(has_no_gpu("vkcreateinstance failed -9"));
        assert!(!is_out_of_memory("decode image failed") && !has_no_gpu("decode image failed"));
    }

    #[test]
    fn a_missing_engine_or_model_is_reported_as_such() {
        let dir = tempfile::tempdir().unwrap();
        let engine = EngineFiles::in_folder(dir.path());
        assert_eq!(probe(&engine, dir.path(), &()), Err(Error::EngineMissing));
        std::fs::write(&engine.program, "").unwrap();
        assert_eq!(probe(&engine, dir.path(), &()), Err(Error::ModelsMissing));
    }
}
