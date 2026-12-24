//! Running the `curl` of this machine, and asking with it whether URLs answer.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use std::sync::Mutex;

use puzzle_diag::{Diagnostic, Severity, codes};
use puzzle_lint::DeadUrl;

/// How many URLs are asked at the same time.
const PARALLEL: usize = 8;

pub const NULL_DEVICE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// A silent `curl` that follows redirects and takes URLs literally.
pub fn curl() -> Command {
    let mut command = Command::new("curl");
    command
        .args(["--silent", "--show-error", "--location", "--globoff"])
        .args([
            "--user-agent",
            concat!("puzzle/", env!("CARGO_PKG_VERSION")),
        ]);
    command
}

/// The URLs that did not answer. An error is an answer that does not go away
/// by itself (`404`, no such host); anything else is a warning.
pub fn dead_urls(urls: &BTreeSet<String>) -> Result<BTreeMap<String, DeadUrl>, Diagnostic> {
    let queue = Mutex::new(urls.iter());
    let next = || queue.lock().ok().and_then(|mut urls| urls.next());
    let worker = || {
        let mut dead = Vec::new();
        while let Some(url) = next() {
            if let Some(reason) = ask(url)? {
                dead.push((url.clone(), reason));
            }
        }
        Ok(dead)
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..PARALLEL.min(urls.len()))
            .map(|_| scope.spawn(worker))
            .collect();
        let mut dead = BTreeMap::new();
        for worker in workers {
            match worker.join() {
                Ok(found) => dead.extend(found?),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        Ok(dead)
    })
}

fn ask(url: &str) -> Result<Option<DeadUrl>, Diagnostic> {
    let output = curl()
        .args(["--max-time", "20", "--retry", "1", "--range", "0-0"])
        .args(["--proto", "=http,https"])
        .args(["--proto-redir", "=http,https"])
        .args(["--output", NULL_DEVICE, "--write-out", "%{http_code}"])
        .args(["--url", url])
        .output()
        .map_err(|e| {
            Diagnostic::new(codes::E_TOOL_CURL, format!("cannot run curl: {e}"))
                .with_hint("`puzzle lint --external` asks the URLs with curl; install it")
        })?;
    Ok(verdict(
        output.status.code(),
        &String::from_utf8_lossy(&output.stdout),
        &String::from_utf8_lossy(&output.stderr),
    ))
}

/// What the exit code, the HTTP status and the error text of curl mean.
fn verdict(exit: Option<i32>, status: &str, stderr: &str) -> Option<DeadUrl> {
    if exit == Some(0) {
        let status = status.trim();
        // 416: the resource is there but has no first byte.
        if status.starts_with(['2', '3']) || status == "416" {
            return None;
        }
        return Some(DeadUrl {
            reason: format!("HTTP {status}"),
            severity: if matches!(status, "404" | "410") {
                Severity::Error
            } else {
                Severity::Warning
            },
        });
    }
    Some(DeadUrl {
        reason: stderr
            .lines()
            .rfind(|line| !line.trim().is_empty())
            .unwrap_or("curl failed")
            .trim()
            .to_owned(),
        // No such host, connection refused, a certificate that does not verify.
        severity: if matches!(exit, Some(6 | 7 | 60)) {
            Severity::Error
        } else {
            Severity::Warning
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn severity(exit: i32, status: &str) -> Option<Severity> {
        verdict(Some(exit), status, "curl: (x) reason\n").map(|d| d.severity)
    }

    #[test]
    fn a_dead_url_is_an_error_only_when_it_stays_dead() {
        for alive in ["200", "206", "304", "416"] {
            assert_eq!(severity(0, alive), None, "{alive}");
        }
        for gone in ["404", "410"] {
            assert_eq!(severity(0, gone), Some(Severity::Error), "{gone}");
        }
        for unclear in ["403", "429", "503"] {
            assert_eq!(severity(0, unclear), Some(Severity::Warning), "{unclear}");
        }
        for exit in [6, 7, 60] {
            assert_eq!(severity(exit, "000"), Some(Severity::Error), "{exit}");
        }
        // 28: timed out.
        assert_eq!(severity(28, "000"), Some(Severity::Warning));
        assert_eq!(
            verdict(Some(7), "000", "curl: (7) refused\n")
                .unwrap()
                .reason,
            "curl: (7) refused"
        );
    }
}
