//! Brand identity: the author, the repository, and the social handle.
//!
//! Kept in one place so the mark, the About card and any future export all point at the
//! same, correct links.

/// Author / maintainer.
pub const AUTHOR: &str = "Nerdy Prince";
/// Public repository URL.
pub const REPO_URL: &str = "https://github.com/Nerdy-Prince/nerdy-prince-aegis";
/// GitHub profile URL.
pub const GITHUB_URL: &str = "https://github.com/Nerdy-Prince";
/// X / Twitter profile URL.
pub const X_URL: &str = "https://x.com/Nerdy_Prince1";
/// X / Twitter handle, for display.
pub const X_HANDLE: &str = "@Nerdy_Prince1";
/// Repository shown as a short label (no scheme).
pub const REPO_LABEL: &str = "github.com/Nerdy-Prince/nerdy-prince-aegis";

/// Open a URL in the user's browser, best effort per platform.
///
/// The only outbound action the UI can take to a URL the user clicked; it opens the
/// system browser rather than fetching anything itself.
pub fn open(url: &str) {
    #[cfg(target_os = "linux")]
    let (program, args): (&str, Vec<&str>) = ("xdg-open", vec![url]);
    #[cfg(target_os = "macos")]
    let (program, args): (&str, Vec<&str>) = ("open", vec![url]);
    #[cfg(target_os = "windows")]
    let (program, args): (&str, Vec<&str>) = ("cmd", vec!["/C", "start", "", url]);
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let (program, args): (&str, Vec<&str>) = ("xdg-open", vec![url]);

    let _ = std::process::Command::new(program).args(args).spawn();
}

/// Gate an outbound link: only `http(s)` URLs with no control characters are opened, so a
/// tampered settings file can never turn a link into a local command or a `file:` read.
pub fn open_checked(url: &str) {
    if is_safe_url(url) {
        open(url);
    }
}

/// Whether `url` uses a scheme we are willing to open (never `file:`/`javascript:` etc.).
#[must_use]
pub fn is_safe_url(url: &str) -> bool {
    let trimmed = url.trim();
    (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        && !trimmed.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_https() {
        for url in [REPO_URL, GITHUB_URL, X_URL] {
            assert!(is_safe_url(url), "{url} must be a safe https URL");
        }
    }

    #[test]
    fn unsafe_schemes_are_rejected() {
        assert!(!is_safe_url("file:///etc/passwd"));
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url("data:text/html,x"));
        assert!(!is_safe_url("https://has\u{0}control"));
    }
}
