//! The command line; the switches are part of the desktop standard.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Window,
    SelfTest,
    UpdateNow,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    pub mode: Mode,
    /// Started by the installer of an update.
    pub updated: bool,
    /// Interface language for this run only.
    pub lang: Option<String>,
}

impl Args {
    /// Unknown arguments are ignored: a shortcut written by another version must still start the app.
    pub fn parse(list: impl IntoIterator<Item = String>) -> Self {
        let mut args = Self::default();
        let mut list = list.into_iter().peekable();
        while let Some(item) = list.next() {
            match item.as_str() {
                "--selftest" => args.mode = Mode::SelfTest,
                "--update-now" if args.mode == Mode::Window => args.mode = Mode::UpdateNow,
                "--updated" => args.updated = true,
                "--lang" => {
                    if let Some(code) = list.next_if(|next| !next.starts_with("--")) {
                        args.lang = language(&code);
                    }
                }
                other => {
                    if let Some(code) = other.strip_prefix("--lang=") {
                        args.lang = language(code);
                    }
                }
            }
        }
        args
    }
}

/// `tr`, `pt-br`; whether the app has that language is for the UI to say.
fn language(code: &str) -> Option<String> {
    let shaped = (2..=8).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || byte == b'-');
    shaped.then(|| code.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Args {
        Args::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn no_arguments_open_the_window() {
        assert_eq!(parse(""), Args::default());
        assert_eq!(parse("--something-new file.txt"), Args::default());
    }

    #[test]
    fn the_self_test_wins_because_it_changes_nothing() {
        assert_eq!(parse("--selftest").mode, Mode::SelfTest);
        assert_eq!(parse("--update-now").mode, Mode::UpdateNow);
        assert_eq!(parse("--update-now --selftest").mode, Mode::SelfTest);
        assert_eq!(parse("--selftest --update-now").mode, Mode::SelfTest);
    }

    #[test]
    fn updated_and_the_language_are_read_together() {
        let args = parse("--updated --lang TR");
        assert!(args.updated && args.mode == Mode::Window);
        assert_eq!(args.lang.as_deref(), Some("tr"));
        assert_eq!(parse("--lang=pt-BR").lang.as_deref(), Some("pt-br"));
    }

    #[test]
    fn a_bad_or_missing_language_is_ignored() {
        assert_eq!(parse("--lang").lang, None);
        assert_eq!(parse("--lang ../../x").lang, None);
        let args = parse("--lang --updated");
        assert!(args.lang.is_none() && args.updated);
    }
}
