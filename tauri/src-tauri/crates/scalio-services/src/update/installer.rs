//! Downloads, verifies and starts the installer.
//!
//! Nothing runs without a matching size, checksum and signature, and only on the user's click.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::{is_sha256, minisign, version, UpdateStatus};
use crate::links::UpdateHosts;
use crate::{app, AppIdentity, Context, Error, Log, Paths, Result};

/// NSIS: silent, waits for the app to close, installs, starts it again.
pub const INSTALLER_ARGUMENTS: [&str; 2] = ["/S", "/UPDATE"];

/// A downloaded and verified installer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedUpdate {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
}

pub struct UpdateInstaller {
    http: reqwest::Client,
    app: AppIdentity,
    folder: PathBuf,
    public_key: String,
    hosts: UpdateHosts,
    log: Log,
}

/// What the file has to be.
#[derive(Clone)]
struct Expected {
    size: u64,
    sha256: String,
    signature: String,
    public_key: String,
}

impl Expected {
    fn check(&self, path: &Path) -> Result<u64> {
        let (size, sha256) = hash_file(path).ok_or(Error::UpdateDownloadFailed)?;
        if sha256 != self.sha256 || (self.size > 0 && size != self.size) {
            return Err(Error::UpdateHashMismatch);
        }
        // Apart from the checksum: whoever can change the manifest can change the checksum, but not sign.
        let signed = File::open(path).is_ok_and(|file| minisign::verify(&self.public_key, &self.signature, file));
        if signed { Ok(size) } else { Err(Error::UpdateBadSignature) }
    }
}

impl UpdateInstaller {
    pub fn new(context: &Context, paths: &Paths) -> Result<Self> {
        Self::with(context, paths, app::UPDATE_PUBLIC_KEY, UpdateHosts::Talivio)
    }

    fn with(context: &Context, paths: &Paths, public_key: &str, hosts: UpdateHosts) -> Result<Self> {
        // Every redirect hop is checked before it is requested.
        let redirects = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > 10 || !hosts.allows(attempt.url()) {
                attempt.error("redirect not allowed")
            } else {
                attempt.follow()
            }
        });
        let http = context.app.http(Duration::from_secs(15 * 60))?.redirect(redirects);
        Ok(Self {
            http: http.build().map_err(|_| Error::NetworkSetup)?,
            app: context.app.clone(),
            folder: paths.updates_root(),
            public_key: public_key.to_owned(),
            hosts,
            log: context.log.clone(),
        })
    }

    /// At start: the installer of a finished update is not needed any more.
    pub fn cleanup_downloads(&self) {
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| !t.is_dir()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    /// `status` has to come from a fresh [`super::UpdateChecker::check`]. `progress` gets the bytes done and, if
    /// known, the total.
    pub async fn download(&self, status: &UpdateStatus, progress: impl Fn(u64, Option<u64>) + Send) -> Result<DownloadedUpdate> {
        let (Some(url), Some(latest)) = (&status.download_url, &status.latest) else { return Err(Error::UpdateNoDownload) };
        let latest = version::parse(latest).ok_or(Error::UpdateNoDownload)?;
        let sha256 = status.sha256.clone().filter(|s| is_sha256(s)).ok_or(Error::UpdateNoChecksum)?;
        let signature = status.signature.clone().filter(|s| !s.trim().is_empty()).ok_or(Error::UpdateBadSignature)?;
        if self.public_key.trim().is_empty() {
            return Err(Error::UpdateBadSignature);
        }
        let url = self.hosts.parse(url).ok_or(Error::UpdateUntrustedHost)?;
        let expected = Expected { size: status.size, sha256, signature, public_key: self.public_key.clone() };

        fs::create_dir_all(&self.folder).map_err(|e| Error::write(&e))?;
        let path = self.folder.join(self.app.installer_file_name(&latest.to_string()));
        if path.is_file() {
            if let Ok(size) = check(&expected, &path).await {
                self.log.info("update", "The package is already downloaded and verified.");
                return self.finish(path, size, expected);
            }
            delete(&path);
        }

        self.log.info("update", &format!("Downloading version {latest}"));
        let partial = with_suffix(&path, ".part");
        let result = match self.fetch(url, &partial, progress).await {
            Ok(()) => check(&expected, &partial).await,
            Err(error) => Err(error),
        };
        let result = match result {
            Ok(size) => fs::rename(&partial, &path).map(|()| size).map_err(|_| Error::UpdateDownloadFailed),
            Err(error) => Err(error),
        };
        match result {
            Ok(size) => {
                self.log.info("update", &format!("Package downloaded and verified · {size} bytes"));
                self.finish(path, size, expected)
            }
            Err(error) => {
                delete(&partial);
                self.log.warn("update", &format!("Download refused or failed: {}", error.code()));
                Err(error)
            }
        }
    }

    /// Verifies the file once more and starts it. After `Ok` the app must release its single-instance lock and exit:
    /// the installer waits for that.
    pub async fn start_installer(&self, update: &DownloadedUpdate) -> Result<()> {
        let path = self.verified_for_start(&update.path, &update.sha256).await?;
        spawn_detached(&path, &self.folder).map_err(|e| {
            self.log.error_with("update", "The installer could not be started", &e);
            Error::UpdateInstallFailed
        })?;
        self.log.info("update", "Installer started; the app closes.");
        Ok(())
    }

    /// The file may have changed since the download. A file that fails is deleted.
    async fn verified_for_start(&self, path: &Path, sha256: &str) -> Result<PathBuf> {
        // Only a file directly in the updates folder, links and `..` resolved.
        let (Ok(real), Ok(folder)) = (fs::canonicalize(path), fs::canonicalize(&self.folder)) else {
            return Err(Error::UpdateNoDownload);
        };
        let Some(name) = real.file_name().filter(|_| real.parent() == Some(folder.as_path()) && real.is_file()) else {
            return Err(Error::UpdateNoDownload);
        };
        let path = self.folder.join(name);
        let signature_file = with_suffix(&path, ".minisig");
        let expected = Expected {
            size: 0,
            sha256: sha256.to_ascii_lowercase(),
            signature: fs::read_to_string(&signature_file).unwrap_or_default(),
            public_key: self.public_key.clone(),
        };
        if let Err(error) = check(&expected, &path).await {
            delete(&path);
            delete(&signature_file);
            self.log.error("update", &format!("Installer not started: {}", error.code()));
            return Err(error);
        }
        Ok(path)
    }

    async fn fetch(&self, url: url::Url, to: &Path, progress: impl Fn(u64, Option<u64>)) -> Result<()> {
        let failed = |_| Error::UpdateDownloadFailed;
        let mut response = self.http.get(url).send().await.map_err(|e| {
            if e.is_redirect() { Error::UpdateUntrustedHost } else { Error::UpdateDownloadFailed }
        })?;
        if !response.status().is_success() {
            self.log.warn("update", &format!("Download answered HTTP {}", response.status().as_u16()));
            return Err(Error::UpdateDownloadFailed);
        }
        let total = response.content_length();
        let mut done = 0;
        let mut file = tokio::fs::File::create(to).await.map_err(failed)?;
        while let Some(chunk) = response.chunk().await.map_err(|_| Error::UpdateDownloadFailed)? {
            file.write_all(&chunk).await.map_err(failed)?;
            done += chunk.len() as u64;
            progress(done, total);
        }
        file.flush().await.map_err(failed)?;
        file.sync_all().await.map_err(failed)
    }

    /// The signature stays next to the package for the second check before the start.
    fn finish(&self, path: PathBuf, size: u64, expected: Expected) -> Result<DownloadedUpdate> {
        fs::write(with_suffix(&path, ".minisig"), &expected.signature).map_err(|e| Error::write(&e))?;
        Ok(DownloadedUpdate { path, size, sha256: expected.sha256 })
    }
}

/// Hashing tens of megabytes would block the async threads.
async fn check(expected: &Expected, path: &Path) -> Result<u64> {
    let (expected, path) = (expected.clone(), path.to_path_buf());
    tokio::task::spawn_blocking(move || expected.check(&path)).await.unwrap_or(Err(Error::UpdateDownloadFailed))
}

fn hash_file(path: &Path) -> Option<(u64, String)> {
    let mut file = File::open(path).ok()?;
    let (mut hasher, mut size, mut buffer) = (Sha256::new(), 0, vec![0; 1 << 16]);
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                hasher.update(&buffer[..n]);
                size += n as u64;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    Some((size, format!("{:x}", hasher.finalize())))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn delete(path: &Path) {
    let _ = fs::remove_file(path);
}

/// Detached, so that the installer lives on when the app exits.
#[cfg(windows)]
fn spawn_detached(path: &Path, folder: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    std::process::Command::new(path)
        .args(INSTALLER_ARGUMENTS)
        .current_dir(folder)
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(drop)
}

#[cfg(not(windows))]
fn spawn_detached(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// None of these tests reaches `spawn_detached`: they stop at `verified_for_start`.
#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::testkit::{context, paths, Mock, Reply, Request, TestKey};

    fn package() -> Vec<u8> {
        let mut bytes = b"MZ fake installer bytes ".to_vec();
        bytes.resize(300_000, b'x');
        bytes
    }

    fn sha(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    struct Kit {
        _dir: tempfile::TempDir,
        mock: Mock,
        installer: UpdateInstaller,
    }

    fn kit(respond: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Kit {
        let dir = tempfile::tempdir().unwrap();
        let mock = Mock::start(respond);
        let key = TestKey::new(1).public_key();
        let installer =
            UpdateInstaller::with(&context(&mock), &paths(dir.path()), &key, UpdateHosts::TalivioOrLoopback).unwrap();
        Kit { _dir: dir, mock, installer }
    }

    impl Kit {
        fn status(&self) -> UpdateStatus {
            UpdateStatus {
                current: "2.3.0".into(),
                latest: Some("2.4.0".into()),
                update_available: true,
                download_url: Some(format!("{}/setup.exe", self.mock.url)),
                sha256: Some(sha(&package())),
                signature: Some(TestKey::new(1).sign(&package())),
                size: package().len() as u64,
                ..UpdateStatus::default()
            }
        }

        async fn refused(&self, status: &UpdateStatus) -> Error {
            let error = self.installer.download(status, |_, _| {}).await.unwrap_err();
            assert_eq!(self.files(), 0, "nothing may stay in the updates folder");
            error
        }

        fn files(&self) -> usize {
            fs::read_dir(&self.installer.folder).map_or(0, |d| d.count())
        }
    }

    #[tokio::test]
    async fn a_verified_package_is_saved_and_reported() {
        let kit = kit(|_| Reply::bytes(&package()));
        let progress = Mutex::new(vec![]);
        let update = kit.installer.download(&kit.status(), |done, total| progress.lock().unwrap().push((done, total))).await.unwrap();
        assert_eq!((update.size, &update.sha256), (300_000, &sha(&package())));
        assert_eq!(fs::read(&update.path).unwrap(), package());
        assert_eq!(update.path, kit.installer.folder.join(kit.installer.app.installer_file_name("2.4.0")));
        assert_eq!(progress.lock().unwrap().last(), Some(&(300_000, Some(300_000))));
        assert_eq!(kit.files(), 2); // the package and its signature
        assert!(kit.installer.verified_for_start(&update.path, &update.sha256).await.is_ok());

        // The same verified package is not downloaded twice.
        kit.installer.download(&kit.status(), |_, _| {}).await.unwrap();
        assert_eq!(kit.mock.requests().len(), 1);

        // A damaged one is.
        fs::write(&update.path, b"damaged").unwrap();
        kit.installer.download(&kit.status(), |_, _| {}).await.unwrap();
        assert_eq!(kit.mock.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_package_with_another_checksum_or_size_is_deleted_and_refused() {
        let kit = kit(|_| Reply::bytes(&package()));
        let status = UpdateStatus { sha256: Some(sha(b"other content")), ..kit.status() };
        assert_eq!(kit.refused(&status).await, Error::UpdateHashMismatch);
        let status = UpdateStatus { size: 5, ..kit.status() };
        assert_eq!(kit.refused(&status).await, Error::UpdateHashMismatch);
    }

    #[tokio::test]
    async fn a_package_signed_by_another_key_is_deleted_and_refused() {
        let kit = kit(|_| Reply::bytes(&package()));
        let forged = TestKey::new(2).with_id_of(&TestKey::new(1)).sign(&package());
        let status = UpdateStatus { signature: Some(forged), ..kit.status() };
        assert_eq!(kit.refused(&status).await, Error::UpdateBadSignature);
    }

    #[tokio::test]
    async fn without_a_checksum_a_signature_or_a_key_nothing_is_downloaded() {
        let mut kit = kit(|_| Reply::bytes(&package()));
        let s = kit.status();
        assert_eq!(kit.refused(&UpdateStatus { sha256: None, ..s.clone() }).await, Error::UpdateNoChecksum);
        assert_eq!(kit.refused(&UpdateStatus { sha256: Some("abc".into()), ..s.clone() }).await, Error::UpdateNoChecksum);
        assert_eq!(kit.refused(&UpdateStatus { signature: Some(" ".into()), ..s.clone() }).await, Error::UpdateBadSignature);
        assert_eq!(kit.refused(&UpdateStatus { download_url: None, ..s.clone() }).await, Error::UpdateNoDownload);
        assert_eq!(kit.refused(&UpdateStatus { latest: Some("../../x".into()), ..s.clone() }).await, Error::UpdateNoDownload);
        kit.installer.public_key = String::new();
        assert_eq!(kit.refused(&s).await, Error::UpdateBadSignature);
        assert_eq!(kit.mock.requests().len(), 0);
    }

    #[tokio::test]
    async fn only_talivio_over_https_is_accepted() {
        let mut kit = kit(|_| Reply::bytes(&package()));
        let loopback = kit.status();
        for url in [
            "https://evil.example/Scalio-setup.exe",
            "http://scalio.talivio.com/download",
            "https://talivio.com.evil.example/x",
            "https://eviltalivio.com/x",
        ] {
            let status = UpdateStatus { download_url: Some(url.into()), ..loopback.clone() };
            assert_eq!(kit.refused(&status).await, Error::UpdateUntrustedHost, "{url}");
        }
        // The rule a release build has also refuses the mock server.
        kit.installer.hosts = UpdateHosts::Talivio;
        assert_eq!(kit.refused(&loopback).await, Error::UpdateUntrustedHost);
        assert_eq!(kit.mock.requests().len(), 0);
    }

    #[tokio::test]
    async fn a_redirect_off_the_domain_is_refused_before_it_is_followed() {
        let foreign = Mock::start(|_| Reply::bytes(&package()));
        let target = foreign.url.replace("127.0.0.1", "localhost");
        let kit = kit(move |_| Reply::redirect(&target));
        assert_eq!(kit.refused(&kit.status()).await, Error::UpdateUntrustedHost);
        assert_eq!(foreign.requests().len(), 0);
    }

    #[tokio::test]
    async fn an_allowed_redirect_is_followed() {
        let kit = kit(|r| if r.path == "/setup.exe" { Reply::redirect("/file") } else { Reply::bytes(&package()) });
        assert!(kit.installer.download(&kit.status(), |_, _| {}).await.is_ok());
    }

    #[tokio::test]
    async fn an_http_error_or_a_cut_connection_is_a_failed_download() {
        let not_found = kit(|_| Reply::json(404, ""));
        assert_eq!(not_found.refused(&not_found.status()).await, Error::UpdateDownloadFailed);
        let cut = kit(|_| Reply { status: 200, headers: vec![("Content-Length", "300000".into())], body: vec![b'x'; 1000] });
        assert_eq!(cut.refused(&cut.status()).await, Error::UpdateDownloadFailed);
    }

    #[tokio::test]
    async fn the_file_is_verified_again_before_the_start() {
        let kit = kit(|_| Reply::bytes(&package()));
        let update = kit.installer.download(&kit.status(), |_, _| {}).await.unwrap();
        fs::write(&update.path, b"changed").unwrap();
        let error = kit.installer.verified_for_start(&update.path, &update.sha256).await.unwrap_err();
        assert_eq!((error, kit.files()), (Error::UpdateHashMismatch, 0));
    }

    #[tokio::test]
    async fn the_signature_is_verified_again_before_the_start() {
        let kit = kit(|_| Reply::bytes(&package()));
        for signature in [Some(TestKey::new(2).sign(&package())), None] {
            let update = kit.installer.download(&kit.status(), |_, _| {}).await.unwrap();
            let file = with_suffix(&update.path, ".minisig");
            match signature {
                Some(text) => fs::write(file, text).unwrap(),
                None => fs::remove_file(file).unwrap(),
            }
            let error = kit.installer.verified_for_start(&update.path, &update.sha256).await.unwrap_err();
            assert_eq!((error, kit.files()), (Error::UpdateBadSignature, 0));
        }
    }

    #[tokio::test]
    async fn only_a_file_in_the_updates_folder_may_be_started() {
        let kit = kit(|_| Reply::bytes(&package()));
        let update = kit.installer.download(&kit.status(), |_, _| {}).await.unwrap();
        let outside = kit.installer.folder.parent().unwrap().join("setup.exe");
        fs::copy(&update.path, &outside).unwrap();
        fs::copy(with_suffix(&update.path, ".minisig"), with_suffix(&outside, ".minisig")).unwrap();
        for path in [outside.clone(), kit.installer.folder.join("../setup.exe"), kit.installer.folder.join("missing.exe"), kit.installer.folder.clone()] {
            let error = kit.installer.verified_for_start(&path, &update.sha256).await.unwrap_err();
            assert_eq!(error, Error::UpdateNoDownload);
        }
        assert!(outside.exists()); // a foreign file is refused, not deleted
    }

    #[test]
    fn can_install_requires_an_address_a_full_checksum_and_a_signature() {
        let kit = kit(|_| Reply::bytes(&[]));
        let s = kit.status();
        assert_eq!(s.installable(), cfg!(windows), "only Windows installs by itself");
        for bad in [
            UpdateStatus { sha256: None, ..s.clone() },
            UpdateStatus { sha256: Some("abc".into()), ..s.clone() },
            UpdateStatus { signature: None, ..s.clone() },
            UpdateStatus { download_url: None, ..s.clone() },
            UpdateStatus { update_available: false, ..s.clone() },
        ] {
            assert!(!bad.installable());
        }
    }

    #[test]
    fn downloads_are_removed_and_the_installer_gets_the_standard_flags() {
        let kit = kit(|_| Reply::bytes(&[]));
        fs::create_dir_all(&kit.installer.folder).unwrap();
        for name in ["Scalio_0.3.0_x86_64-setup.exe", "Scalio_0.3.0_x86_64-setup.exe.minisig", "x.part"] {
            fs::write(kit.installer.folder.join(name), "x").unwrap();
        }
        kit.installer.cleanup_downloads();
        assert_eq!(kit.files(), 0);
        assert_eq!(INSTALLER_ARGUMENTS.join(" "), "/S /UPDATE");
    }
}
