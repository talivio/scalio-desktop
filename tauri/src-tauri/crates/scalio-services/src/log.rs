//! Plain log file, same names, format and rotation as 0.3.x.

use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const KEPT_ARCHIVES: u32 = 3;
const DEBUG_MARKER: &str = "scalio.debug";

/// Cheap to clone. Writing never fails outwards: a full disk must not stop the app's real work.
///
/// Callers never pass file names, paths or tokens.
#[derive(Clone)]
pub struct Log(Arc<Inner>);

struct Inner {
    directory: PathBuf,
    verbose: AtomicBool,
    gate: Mutex<()>,
}

impl Log {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self(Arc::new(Inner { directory: directory.into(), verbose: AtomicBool::new(false), gate: Mutex::new(()) }))
    }

    pub fn directory(&self) -> &Path {
        &self.0.directory
    }

    pub fn current_file(&self) -> PathBuf {
        self.0.directory.join("scalio.log")
    }

    /// Debug lines are written only while a `scalio.debug` file is in the log folder.
    pub fn verbose(&self) -> bool {
        self.0.verbose.load(Ordering::Relaxed)
    }

    /// Once per process: rolls a full file over and writes the header lines.
    pub fn start(&self, role: &str, version: &str) {
        let _ = fs::create_dir_all(&self.0.directory);
        self.0.verbose.store(self.0.directory.join(DEBUG_MARKER).is_file(), Ordering::Relaxed);
        self.roll();
        self.info(role, &"─".repeat(45));
        self.info(
            role,
            &format!("Scalio {version} · {} · {} · pid {}", os_version(), std::env::consts::ARCH, std::process::id()),
        );
    }

    pub fn debug(&self, source: &str, message: &str) {
        if self.verbose() {
            self.write("DBG", source, message);
        }
    }

    pub fn info(&self, source: &str, message: &str) {
        self.write("INF", source, message);
    }

    pub fn warn(&self, source: &str, message: &str) {
        self.write("WRN", source, message);
    }

    pub fn error(&self, source: &str, message: &str) {
        self.write("ERR", source, message);
    }

    /// Error line with the type and text of the cause.
    pub fn error_with<E: Display>(&self, source: &str, message: &str, cause: &E) {
        let kind = std::any::type_name::<E>().rsplit("::").next().unwrap_or("error");
        self.write("ERR", source, &format!("{message} · {kind}: {cause}"));
    }

    /// All files as one text, oldest first.
    pub fn read_all(&self) -> String {
        let mut text = String::new();
        for path in (1..=KEPT_ARCHIVES).rev().map(|i| self.archive(i)).chain([self.current_file()]) {
            match fs::read(&path) {
                Ok(bytes) => text.push_str(&String::from_utf8_lossy(&bytes)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => text.push_str(&format!("(log could not be read: {})\n", e.kind())),
            }
        }
        text
    }

    /// Deletes every `scalio*.log`; a locked file stays.
    pub fn clear(&self) {
        let _gate = self.0.gate.lock().unwrap_or_else(PoisonError::into_inner);
        for entry in fs::read_dir(&self.0.directory).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.starts_with("scalio") && name.ends_with(".log") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn archive(&self, index: u32) -> PathBuf {
        self.0.directory.join(format!("scalio.{index}.log"))
    }

    fn write(&self, tag: &str, source: &str, message: &str) {
        let line = format!("{} {tag} [{source}] {message}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"));
        let _gate = self.0.gate.lock().unwrap_or_else(PoisonError::into_inner);
        // Open-write-close per line, so that a second process can write to the same file.
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(self.current_file()) {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn roll(&self) {
        let _gate = self.0.gate.lock().unwrap_or_else(PoisonError::into_inner);
        let current = self.current_file();
        if !fs::metadata(&current).is_ok_and(|m| m.len() >= MAX_BYTES) {
            return;
        }
        let _ = fs::remove_file(self.archive(KEPT_ARCHIVES));
        for index in (1..KEPT_ARCHIVES).rev() {
            let _ = fs::rename(self.archive(index), self.archive(index + 1));
        }
        let _ = fs::rename(&current, self.archive(1));
    }
}

/// Same text as .NET's `Environment.OSVersion.VersionString`.
pub(crate) fn os_version() -> String {
    #[cfg(windows)]
    {
        let v = windows_version::OsVersion::current();
        format!("Microsoft Windows NT {}.{}.{}.0", v.major, v.minor, v.build)
    }
    #[cfg(not(windows))]
    {
        std::env::consts::OS.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logging_never_fails_even_without_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("file");
        fs::write(&blocked, "x").unwrap();
        let log = Log::new(blocked.join("logs"));
        log.start("app", "1.0.0");
        log.info("test", "nowhere to go");
        log.clear();
        assert_eq!(fs::read_to_string(&blocked).unwrap(), "x");
    }

    #[test]
    fn an_error_line_carries_the_type_and_the_message() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path());
        log.start("app", "1.2.3");
        log.error_with("test", "step failed", &std::io::Error::other("disk gone"));
        let text = log.read_all();
        assert!(text.contains("ERR [test] step failed · Error: disk gone"), "{text}");
        assert!(text.contains("Scalio 1.2.3 · "));
        let first = text.lines().next().unwrap();
        // 2026-12-22 10:00:00.123 INF [app] ───
        assert!(chrono::NaiveDateTime::parse_from_str(&first[..23], "%Y-%m-%d %H:%M:%S%.3f").is_ok(), "{first}");
        assert!(first[23..].starts_with(" INF [app] ─"));
    }

    #[test]
    fn debug_lines_need_the_marker_file() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path());
        log.start("app", "1");
        log.debug("test", "hidden");
        fs::write(dir.path().join(DEBUG_MARKER), "").unwrap();
        log.start("app", "1");
        log.debug("test", "shown");
        let text = log.read_all();
        assert!(!text.contains("hidden") && text.contains("DBG [test] shown"));
    }

    #[test]
    fn a_full_file_rolls_over_at_start_and_three_archives_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path());
        for (name, text) in [("scalio.1.log", "one\n"), ("scalio.2.log", "two\n"), ("scalio.3.log", "three\n")] {
            fs::write(dir.path().join(name), text).unwrap();
        }
        fs::write(log.current_file(), vec![b'x'; MAX_BYTES as usize]).unwrap();
        log.start("app", "1");
        assert_eq!(fs::read_to_string(dir.path().join("scalio.3.log")).unwrap(), "two\n");
        assert_eq!(fs::read_to_string(dir.path().join("scalio.2.log")).unwrap(), "one\n");
        assert_eq!(fs::metadata(dir.path().join("scalio.1.log")).unwrap().len(), MAX_BYTES);
        assert!(fs::metadata(log.current_file()).unwrap().len() < 1000);
        assert!(log.read_all().starts_with("two\none\nxxx"));
        log.clear();
        assert_eq!(log.read_all(), "");
    }
}
