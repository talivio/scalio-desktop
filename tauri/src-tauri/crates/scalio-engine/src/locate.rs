//! Where the engine program and its models are.

use std::path::{Path, PathBuf};

use crate::{Error, Model, Result};

pub const PROGRAM: &str = if cfg!(windows) { "realesrgan-ncnn-vulkan.exe" } else { "realesrgan-ncnn-vulkan" };

#[derive(Debug, Clone)]
pub struct EngineFiles {
    pub program: PathBuf,
    pub models: PathBuf,
}

impl EngineFiles {
    /// Program and `models` side by side in one folder.
    pub fn in_folder(folder: &Path) -> Self {
        Self { program: folder.join(PROGRAM), models: folder.join("models") }
    }

    /// `SCALIO_ENGINE_PATH`, else the folder shipped with the app.
    pub fn from_system() -> Self {
        if let Some(folder) = std::env::var_os("SCALIO_ENGINE_PATH").filter(|v| !v.is_empty()) {
            return Self::in_folder(Path::new(&folder));
        }
        let exe = std::env::current_exe().unwrap_or_default();
        Self::beside(exe.parent().unwrap_or(Path::new(".")))
    }

    fn beside(exe_dir: &Path) -> Self {
        // In a signed macOS bundle programs belong in Contents/MacOS and data in Contents/Resources.
        if cfg!(target_os = "macos") {
            let contents = exe_dir.parent().unwrap_or(exe_dir);
            return Self { program: exe_dir.join(PROGRAM), models: contents.join("Resources/engine/models") };
        }
        // The .deb and the AppImage keep the program in usr/bin and the rest in usr/lib/scalio.
        let system = exe_dir.join("../lib/scalio/engine");
        if cfg!(target_os = "linux") && system.is_dir() {
            return Self::in_folder(&system);
        }
        Self::in_folder(&exe_dir.join("engine"))
    }

    pub fn check(&self, model: Model) -> Result<()> {
        if !self.program.is_file() {
            return Err(Error::EngineMissing);
        }
        let present = |extension| self.models.join(format!("{}.{extension}", model.file_stem())).is_file();
        if present("param") && present("bin") { Ok(()) } else { Err(Error::ModelsMissing) }
    }
}
