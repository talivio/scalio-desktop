//! Data folders (STANDARD.md section 5) and the one-time copy out of the 0.3 folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

const PORTABLE_MARKER: &str = "scalio.portable";
const PORTABLE_FOLDER: &str = "Scalio.Data";
pub const MIGRATED_NOTE: &str = "migrated-from.txt";

/// Old downloads and rebuildable WebView2 caches are not copied.
const SKIPPED_FOLDERS: [&str; 11] = [
    "updates",
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "ShaderCache",
    "Crashpad",
];

/// Sign-in files of versions before 0.3; nothing reads them any more, so an old token is not copied around.
const SKIPPED_FILES: [&str; 2] = ["session.dat", "entitlement.json"];

/// Where the folders are; tests pass temp folders.
#[derive(Debug, Clone)]
pub struct Roots {
    pub data: PathBuf,
    pub cache: PathBuf,
    /// `None` = `logs` inside the cache.
    pub logs: Option<PathBuf>,
    /// The 0.3.x folder, which held everything.
    pub legacy: PathBuf,
    /// Folder of the running program; portable mode is decided there and nowhere else.
    pub exe_dir: Option<PathBuf>,
}

impl Roots {
    /// Windows: `%APPDATA%` and `%LOCALAPPDATA%`. macOS: `~/Library`. Linux: the XDG folders.
    /// `None` when the system does not know the profile folders.
    pub fn from_system() -> Option<Self> {
        let own = |root: PathBuf| root.join("Talivio").join("Scalio");
        #[cfg(target_os = "macos")]
        let logs = Some(own(dirs::home_dir()?.join("Library").join("Logs")));
        #[cfg(target_os = "linux")]
        let logs = Some(own(dirs::state_dir()?));
        #[cfg(windows)]
        let logs = None;
        Some(Self {
            data: own(dirs::data_dir()?),
            cache: own(dirs::cache_dir()?),
            logs,
            legacy: dirs::data_local_dir()?.join("Scalio"),
            exe_dir: std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)),
        })
    }

    #[cfg(test)]
    pub(crate) fn under(root: &Path) -> Self {
        Self {
            data: root.join("Roaming/Talivio/Scalio"),
            cache: root.join("Local/Talivio/Scalio"),
            logs: None,
            legacy: root.join("Local/Scalio"),
            exe_dir: None,
        }
    }
}

/// The folders this run uses.
#[derive(Debug, Clone)]
pub struct Paths {
    data: PathBuf,
    cache: PathBuf,
    logs: PathBuf,
    portable: bool,
}

impl Paths {
    /// Copies the old folder if needed, then resolves. If the copy failed, this run stays on the old folder and
    /// the next start tries again.
    pub fn prepare(roots: &Roots) -> (Self, MigrationResult) {
        let portable = portable_root(roots.exe_dir.as_deref());
        let result = migrate_legacy(roots, portable.is_some());
        (Self::with_portable(roots, portable), result)
    }

    /// Resolves without copying anything.
    pub fn resolve(roots: &Roots) -> Self {
        Self::with_portable(roots, portable_root(roots.exe_dir.as_deref()))
    }

    fn with_portable(roots: &Roots, portable: Option<PathBuf>) -> Self {
        let is_portable = portable.is_some();
        let (data, cache) = match portable {
            Some(root) => (root.clone(), root),
            None if !roots.data.is_dir() && roots.legacy.is_dir() => (roots.legacy.clone(), roots.legacy.clone()),
            None => (roots.data.clone(), roots.cache.clone()),
        };
        // An own log folder only in the normal layout; portable and old-folder runs keep everything together.
        let logs = roots.logs.clone().filter(|_| data == roots.data).unwrap_or_else(|| cache.join("logs"));
        Self { data, cache, logs, portable: is_portable }
    }

    pub fn data_root(&self) -> &Path {
        &self.data
    }

    pub fn cache_root(&self) -> &Path {
        &self.cache
    }

    pub fn is_portable(&self) -> bool {
        self.portable
    }

    pub fn web_view_root(&self) -> PathBuf {
        self.cache.join("WebView2")
    }

    pub fn updates_root(&self) -> PathBuf {
        self.cache.join("updates")
    }

    pub fn logs_root(&self) -> PathBuf {
        self.logs.clone()
    }

    pub(crate) fn update_file(&self) -> PathBuf {
        self.data.join("update.json")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MigrationOutcome {
    NotNeeded,
    Copied,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationResult {
    pub outcome: MigrationOutcome,
    pub files: usize,
    pub bytes: u64,
    pub error: Option<String>,
}

struct PlannedFile {
    from: PathBuf,
    to: PathBuf,
    size: u64,
}

fn migrate_legacy(roots: &Roots, portable: bool) -> MigrationResult {
    let (legacy, data) = (&roots.legacy, &roots.data);
    if portable || !legacy.is_dir() || data.is_dir() {
        return MigrationResult { outcome: MigrationOutcome::NotNeeded, files: 0, bytes: 0, error: None };
    }
    // Everything goes to a side folder first; the rename at the end is what makes the copy count.
    let mut stage = data.as_os_str().to_owned();
    stage.push(".migrating");
    let stage = PathBuf::from(stage);

    match copy_legacy(roots, &stage) {
        Ok((files, bytes)) => MigrationResult { outcome: MigrationOutcome::Copied, files, bytes, error: None },
        Err(e) => {
            // If this fails too, the next attempt starts by removing it.
            let _ = fs::remove_dir_all(&stage);
            MigrationResult { outcome: MigrationOutcome::Failed, files: 0, bytes: 0, error: Some(e.to_string()) }
        }
    }
}

fn copy_legacy(roots: &Roots, stage: &Path) -> io::Result<(usize, u64)> {
    let Roots { legacy, data, cache, .. } = roots;
    let logs = roots.logs.clone().unwrap_or_else(|| cache.join("logs"));
    if stage.is_dir() {
        fs::remove_dir_all(stage)?;
    }
    let mut plan = Vec::new();
    plan_folder(legacy, stage, false, &mut plan)?;
    for (name, to) in [("WebView2", cache.join("WebView2")), ("logs", logs)] {
        let from = legacy.join(name);
        if from.is_dir() {
            plan_folder(&from, &to, true, &mut plan)?;
        }
    }
    fs::create_dir_all(stage)?;

    let (mut copied, mut bytes) = (0, 0);
    for file in &plan {
        if let Some(parent) = file.to.parent() {
            fs::create_dir_all(parent)?;
        }
        // Only possible in the cache, when a new profile already ran once: that one is newer.
        if file.to.is_file() {
            bytes += fs::metadata(&file.to)?.len();
        } else {
            fs::copy(&file.from, &file.to)?;
            copied += 1;
            bytes += file.size;
        }
    }

    let (mut present, mut written) = (0, 0);
    for file in &plan {
        if let Ok(meta) = fs::metadata(&file.to) {
            present += 1;
            written += meta.len();
        }
    }
    if present != plan.len() || written != bytes {
        return Err(io::Error::other(format!("Verification failed: {present}/{} files, {written}/{bytes} bytes.", plan.len())));
    }

    let note = format!(
        "Copied from {} on {} ({copied} files, {bytes} bytes).\r\n\
         The old folder was not changed. Caches went to {}.\r\n",
        legacy.display(),
        chrono::Utc::now().to_rfc3339(),
        cache.display(),
    );
    fs::write(stage.join(MIGRATED_NOTE), note)?;
    if let Some(parent) = data.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(stage, data)?;
    Ok((copied, bytes))
}

fn plan_folder(from: &Path, to: &Path, recursive: bool, plan: &mut Vec<PlannedFile>) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let meta = fs::metadata(entry.path())?;
        if meta.is_file() && SKIPPED_FILES.iter().any(|s| name.eq_ignore_ascii_case(s)) {
            continue;
        }
        if meta.is_file() {
            plan.push(PlannedFile { from: entry.path(), to: to.join(&name), size: meta.len() });
        } else if recursive && !SKIPPED_FOLDERS.iter().any(|s| name.eq_ignore_ascii_case(s)) {
            plan_folder(&entry.path(), &to.join(&name), true, plan)?;
        }
    }
    Ok(())
}

/// The marker next to the exe turns portable mode on, but only if that folder can really be written.
fn portable_root(exe_dir: Option<&Path>) -> Option<PathBuf> {
    let dir = exe_dir?;
    if !dir.join(PORTABLE_MARKER).is_file() {
        return None;
    }
    let root = dir.join(PORTABLE_FOLDER);
    fs::create_dir_all(&root).ok()?;
    let probe = root.join(".write-test");
    fs::write(&probe, "1").ok()?;
    fs::remove_file(&probe).ok()?;
    Some(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Old {
        _dir: tempfile::TempDir,
        roots: Roots,
        legacy: PathBuf,
        data: PathBuf,
        cache: PathBuf,
    }

    fn put(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn count(folder: &Path) -> usize {
        fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| if p.is_dir() { count(&p) } else { 1 })
            .sum()
    }

    fn empty() -> Old {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("exe");
        fs::create_dir_all(&exe).unwrap();
        let roots = Roots { exe_dir: Some(exe), ..Roots::under(dir.path()) };
        Old { legacy: roots.legacy.clone(), data: roots.data.clone(), cache: roots.cache.clone(), roots, _dir: dir }
    }

    fn old_install() -> Old {
        let old = empty();
        put(old.legacy.join("update.json"), "old");
        put(old.legacy.join("window.json"), "{}");
        put(old.legacy.join("WebView2/EBWebView/Default/Local Storage/prefs"), "p");
        put(old.legacy.join("WebView2/EBWebView/Default/Cache/data_0"), "cache");
        put(old.legacy.join("logs/scalio.log"), "old log");
        put(old.legacy.join("updates/setup.exe"), "x");
        put(old.legacy.join("session.dat"), "token");
        old
    }

    #[test]
    fn old_data_is_copied_verified_and_the_old_folder_is_left_untouched() {
        let old = old_install();
        let before = count(&old.legacy);
        let (paths, result) = Paths::prepare(&old.roots);

        assert_eq!(result.outcome, MigrationOutcome::Copied);
        assert_eq!(result.files, 4); // update, window, Local Storage prefs, log
        assert_eq!(paths.data_root(), old.data);
        assert_eq!(paths.cache_root(), old.cache);
        assert_eq!(fs::read_to_string(paths.update_file()).unwrap(), "old");
        assert_eq!(fs::read_to_string(paths.data_root().join("window.json")).unwrap(), "{}");
        let prefs = paths.web_view_root().join("EBWebView/Default/Local Storage/prefs");
        assert_eq!(fs::read_to_string(prefs).unwrap(), "p");
        assert_eq!(fs::read_to_string(paths.logs_root().join("scalio.log")).unwrap(), "old log");
        let note = fs::read_to_string(old.data.join(MIGRATED_NOTE)).unwrap();
        assert!(note.contains(&old.legacy.display().to_string()));

        assert!(!paths.web_view_root().join("EBWebView/Default/Cache").exists());
        assert!(!paths.updates_root().exists());
        assert!(!old.data.join("session.dat").exists());
        assert_eq!(count(&old.legacy), before);
        assert!(!old.data.with_file_name("Scalio.migrating").exists());

        // The second start has nothing to do.
        assert_eq!(Paths::prepare(&old.roots).1.outcome, MigrationOutcome::NotNeeded);
    }

    #[test]
    fn when_both_folders_exist_nothing_happens() {
        let old = old_install();
        put(old.data.join("update.json"), "new");
        let (paths, result) = Paths::prepare(&old.roots);
        assert_eq!(result.outcome, MigrationOutcome::NotNeeded);
        assert_eq!(fs::read_to_string(paths.update_file()).unwrap(), "new");
        assert!(!old.cache.exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_copy_leaves_no_new_folder_so_the_next_start_retries() {
        use std::os::windows::fs::OpenOptionsExt;
        let old = old_install();
        let lock = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(old.legacy.join("update.json")).unwrap();

        let (paths, failed) = Paths::prepare(&old.roots);
        assert_eq!(failed.outcome, MigrationOutcome::Failed);
        assert!(failed.error.is_some());
        assert!(!old.data.exists());
        assert!(!old.data.with_file_name("Scalio.migrating").exists());
        // This run keeps working on the old folder.
        assert_eq!(paths.data_root(), old.legacy);
        assert_eq!(paths.cache_root(), old.legacy);

        drop(lock);
        let (paths, retried) = Paths::prepare(&old.roots);
        assert_eq!(retried.outcome, MigrationOutcome::Copied);
        assert_eq!(fs::read_to_string(paths.update_file()).unwrap(), "old");
    }

    #[test]
    fn portable_mode_uses_the_folder_next_to_the_exe_and_never_migrates() {
        let old = old_install();
        let exe = old.roots.exe_dir.clone().unwrap();
        put(exe.join(PORTABLE_MARKER), "");
        let (paths, result) = Paths::prepare(&old.roots);
        assert_eq!(result.outcome, MigrationOutcome::NotNeeded);
        assert!(!old.data.exists());
        assert!(paths.is_portable());
        assert_eq!(paths.data_root(), exe.join(PORTABLE_FOLDER));
        assert_eq!(paths.cache_root(), exe.join(PORTABLE_FOLDER));
        assert_eq!(count(paths.data_root()), 0); // the write probe is gone
    }

    #[test]
    fn an_unwritable_portable_folder_falls_back_to_the_normal_location() {
        let old = empty();
        let exe = old.roots.exe_dir.clone().unwrap();
        put(exe.join(PORTABLE_MARKER), "");
        put(exe.join(PORTABLE_FOLDER), "a file in the way");
        let paths = Paths::resolve(&old.roots);
        assert!(!paths.is_portable());
        assert_eq!(paths.data_root(), old.data);
    }
}
