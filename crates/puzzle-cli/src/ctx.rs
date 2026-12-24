//! What every command receives: where to work, the environment, the printer.

use std::path::PathBuf;

use puzzle_config::{Env, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes};

use crate::printer::Printer;

/// The environment variables Puzzle reads, taken once at start-up.
#[derive(Debug, Default)]
pub struct Environment {
    pub puzzle_profile: Option<PathBuf>,
    pub puzzle_drawio: Option<String>,
    pub source_date_epoch: Option<String>,
    pub no_color: bool,
    /// There is a display to open a browser on (`DISPLAY` or
    /// `WAYLAND_DISPLAY`; it matters on Linux only).
    pub display: bool,
    /// Where the releases are, for a mirror of GitHub. The installer scripts
    /// read the same variable.
    pub github_base_url: Option<String>,
    /// The receipt the installer scripts write.
    pub install_receipt: Option<PathBuf>,
}

impl Environment {
    pub fn from_process() -> Self {
        let non_empty = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        Self {
            puzzle_profile: non_empty("PUZZLE_PROFILE").map(PathBuf::from),
            puzzle_drawio: non_empty("PUZZLE_DRAWIO").map(|v| v.to_string_lossy().into_owned()),
            source_date_epoch: non_empty("SOURCE_DATE_EPOCH")
                .map(|v| v.to_string_lossy().into_owned()),
            no_color: non_empty("NO_COLOR").is_some(),
            display: ["DISPLAY", "WAYLAND_DISPLAY"]
                .into_iter()
                .any(|name| non_empty(name).is_some()),
            github_base_url: non_empty("PUZZLE_CLI_INSTALLER_GITHUB_BASE_URL")
                .map(|v| v.to_string_lossy().into_owned()),
            install_receipt: non_empty("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    if cfg!(windows) {
                        non_empty("LOCALAPPDATA").map(PathBuf::from)
                    } else {
                        non_empty("HOME").map(|home| PathBuf::from(home).join(".config"))
                    }
                })
                .map(|config| config.join("puzzle-cli").join("puzzle-cli-receipt.json")),
        }
    }
}

/// `SOURCE_DATE_EPOCH` as Unix seconds.
pub fn parse_epoch(value: Option<&str>) -> Result<Option<i64>, Diagnostic> {
    match value {
        None => Ok(None),
        Some(text) => text.trim().parse::<i64>().map(Some).map_err(|_| {
            Diagnostic::new(
                codes::E_USAGE,
                format!("SOURCE_DATE_EPOCH must be an integer number of seconds, got \"{text}\""),
            )
        }),
    }
}

pub struct Ctx {
    /// The directory the command works in: `--cwd`, or the current one.
    pub dir: PathBuf,
    pub printer: Printer,
    pub environment: Environment,
    /// `SOURCE_DATE_EPOCH`.
    pub epoch: Option<i64>,
    pub verbose: u8,
}

impl Ctx {
    /// What `puzzle-config` takes from the environment.
    pub fn config_env(&self) -> Env {
        Env {
            profile: self.environment.puzzle_profile.clone(),
            drawio: self.environment.puzzle_drawio.clone(),
        }
    }

    pub fn load(&self) -> Result<Workspace, Diagnostics> {
        puzzle_config::load(&self.dir, &self.config_env())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_date_epoch_is_an_integer() {
        assert_eq!(parse_epoch(None).unwrap(), None);
        assert_eq!(
            parse_epoch(Some("1700000000")).unwrap(),
            Some(1_700_000_000)
        );
        assert_eq!(parse_epoch(Some(" 42 ")).unwrap(), Some(42));
        let err = parse_epoch(Some("yesterday")).unwrap_err();
        assert_eq!(err.code, codes::E_USAGE);
        assert!(err.message.contains("yesterday"));
    }
}
