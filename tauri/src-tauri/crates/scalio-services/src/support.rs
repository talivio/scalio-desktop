//! One readable text file for support. Plain text, so that the user can see what is being sent.

use std::fs;
use std::path::PathBuf;

use crate::{Context, Error, Paths, Result};

/// Writes the file into the log folder and returns its path. `extra` holds rows from the app, such as the UI language.
pub fn write_bundle(context: &Context, paths: &Paths, extra: &[(&str, String)]) -> Result<PathBuf> {
    let directory = context.log.directory();
    fs::create_dir_all(directory).map_err(|e| Error::write(&e))?;
    let path = directory.join(format!("scalio-support-{}.txt", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    // With a BOM: older Windows editors need it to detect UTF-8.
    let text = format!("\u{feff}{}", build(context, paths, extra));
    fs::write(&path, text).map_err(|e| Error::write(&e))?;
    Ok(path)
}

fn build(context: &Context, paths: &Paths, extra: &[(&str, String)]) -> String {
    let (app, log) = (&context.app, &context.log);
    let mut rows = vec![
        ("Created", chrono::Local::now().format("%Y-%m-%d %H:%M:%S %:z").to_string()),
        ("Version", app.version().to_owned()),
        ("System", crate::log::os_version()),
        ("Platform", app.platform()),
        ("Portable", if paths.is_portable() { "yes" } else { "no" }.to_owned()),
        ("Data root", paths.data_root().display().to_string()),
        ("Cache", paths.cache_root().display().to_string()),
        ("App", format!("{} · channel {}", app.header_value(), app.channel().as_str())),
        ("Verbose log", if log.verbose() { "on" } else { "off" }.to_owned()),
    ];
    rows.extend(extra.iter().cloned());

    let mut text = format!("Scalio support bundle\n{}\n", "═".repeat(44));
    for (key, value) in rows {
        text.push_str(&format!("{key:<11}: {value}\n"));
    }
    text.push_str(&format!("\nLog\n{}\n", "─".repeat(24)));
    text.push_str(&log.read_all());
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{context_with_log, paths, Mock};
    use crate::{Channel, Log};

    #[test]
    fn the_bundle_carries_the_environment_the_log_and_the_extra_rows() {
        let dir = tempfile::tempdir().unwrap();
        let paths = paths(dir.path());
        let context = context_with_log(&Mock::closed(), Log::new(paths.logs_root()), "1.2.3", Channel::Stable);
        context.log.start("app", "1.2.3");
        context.log.info("test", "a line from the log");
        let path = write_bundle(&context, &paths, &[("Language", "tr".into())]).unwrap();
        assert_eq!(path.parent().unwrap(), paths.logs_root());
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        let text = String::from_utf8(bytes).unwrap();
        for part in ["Scalio support bundle", "Language   : tr", "a line from the log", "channel stable"] {
            assert!(text.contains(part), "{part}\n{text}");
        }
    }
}
