use std::process::{Command, Stdio};
use tauri::Url;

/// Build profile controlling whether the local Vite dev server origin is treated
/// as an internal webview origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WebviewBuildMode {
    Debug,
    Release,
}

impl WebviewBuildMode {
    const fn current() -> Self {
        if cfg!(debug_assertions) {
            Self::Debug
        } else {
            Self::Release
        }
    }
}

/// Validates that `raw` is an external `http://` or `https://` URL with a host.
///
/// Returns the normalized URL string on success.
pub(crate) fn validate_external_http_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty".to_string());
    }
    let parsed = Url::parse(trimmed).map_err(|err| format!("invalid URL: {err}"))?;
    match parsed.scheme() {
        "http" | "https" if parsed.has_host() => Ok(parsed.into()),
        "http" | "https" => Err("URL must include a host".to_string()),
        scheme => Err(format!("unsupported URL scheme '{scheme}'")),
    }
}

/// Returns `true` when `url` is an internal RelayPod webview origin for `mode`.
pub(crate) fn is_internal_webview_url_for(url: &Url, mode: WebviewBuildMode) -> bool {
    match url.scheme() {
        "tauri" | "about" => true,
        "http" | "https" if url.host_str() == Some("tauri.localhost") => true,
        "http"
            if mode == WebviewBuildMode::Debug
                && matches!(url.host_str(), Some("localhost" | "127.0.0.1"))
                && url.port() == Some(5173) =>
        {
            true
        }
        _ => false,
    }
}

/// Returns `true` when `url` is an internal RelayPod webview origin that may
/// navigate inside the desktop window in the current build mode.
pub(crate) fn is_internal_webview_url(url: &Url) -> bool {
    is_internal_webview_url_for(url, WebviewBuildMode::current())
}

fn run_launcher(command: &mut Command) -> Result<(), String> {
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|err| format!("failed to launch browser: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("browser launcher exited with status {status}"))
    }
}

fn open_validated_external_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        cmd.arg(url);
        run_launcher(&mut cmd)
    }

    #[cfg(target_os = "linux")]
    {
        let mut cmd = Command::new("xdg-open");
        cmd.arg(url);
        run_launcher(&mut cmd)
    }

    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("rundll32");
        cmd.args(["url.dll,FileProtocolHandler", url]);
        run_launcher(&mut cmd)
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = url;
        Err("opening external URLs is not supported on this platform".to_string())
    }
}

/// Validates and opens an external `http://` or `https://` URL in the system's
/// default browser, waiting for and reaping the launcher process.
pub(crate) fn open_external_url_blocking(raw: &str) -> Result<(), String> {
    let url = validate_external_http_url(raw)?;
    open_validated_external_url(&url)
}

#[tauri::command]
pub(crate) async fn host_open_external_url(url: String) -> Result<(), String> {
    let validated = validate_external_http_url(&url)?;
    tokio::task::spawn_blocking(move || open_validated_external_url(&validated))
        .await
        .map_err(|err| format!("browser launcher task failed: {err}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_and_https_urls() {
        assert_eq!(
            validate_external_http_url("https://github.com/parsablelabs/relaypod/issues/26")
                .expect("valid https url"),
            "https://github.com/parsablelabs/relaypod/issues/26"
        );
        assert_eq!(
            validate_external_http_url("  http://example.com/path?a=1&b=2#top  ")
                .expect("valid http url"),
            "http://example.com/path?a=1&b=2#top"
        );
    }

    #[test]
    fn rejects_non_http_and_malformed_urls() {
        for invalid in [
            "",
            "   ",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,<h1>hi</h1>",
            "mailto:user@example.com",
            "ftp://example.com/file",
            "https://",
            "not a url",
        ] {
            assert!(
                validate_external_http_url(invalid).is_err(),
                "expected invalid URL to be rejected: {invalid:?}"
            );
        }
    }

    #[test]
    fn classifies_internal_vs_external_webview_urls_for_debug_and_release() {
        for always_internal in [
            "tauri://localhost/index.html",
            "http://tauri.localhost/index.html",
            "https://tauri.localhost/",
            "about:blank",
        ] {
            let parsed = Url::parse(always_internal).expect("parse internal url");
            assert!(
                is_internal_webview_url_for(&parsed, WebviewBuildMode::Debug),
                "expected internal URL to be allowed in debug: {always_internal}"
            );
            assert!(
                is_internal_webview_url_for(&parsed, WebviewBuildMode::Release),
                "expected internal URL to be allowed in release: {always_internal}"
            );
        }

        for dev_server in ["http://localhost:5173/", "http://127.0.0.1:5173/"] {
            let parsed = Url::parse(dev_server).expect("parse dev server url");
            assert!(
                is_internal_webview_url_for(&parsed, WebviewBuildMode::Debug),
                "expected dev server URL to be allowed in debug: {dev_server}"
            );
            assert!(
                !is_internal_webview_url_for(&parsed, WebviewBuildMode::Release),
                "expected dev server URL to be blocked in release: {dev_server}"
            );
            assert_eq!(
                is_internal_webview_url(&parsed),
                cfg!(debug_assertions),
                "expected current-mode helper to match build profile for {dev_server}"
            );
        }

        for always_external in [
            "http://localhost:3000/dashboard",
            "http://127.0.0.1:8080/api",
            "https://github.com/parsablelabs/relaypod/issues/26",
            "http://example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
        ] {
            let parsed = Url::parse(always_external).expect("parse external url");
            assert!(
                !is_internal_webview_url_for(&parsed, WebviewBuildMode::Debug),
                "expected external/unsafe URL to be blocked in debug: {always_external}"
            );
            assert!(
                !is_internal_webview_url_for(&parsed, WebviewBuildMode::Release),
                "expected external/unsafe URL to be blocked in release: {always_external}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn reaps_launcher_and_reports_exit_status() {
        let mut ok_cmd = Command::new("/usr/bin/true");
        assert!(
            run_launcher(&mut ok_cmd).is_ok(),
            "expected zero-exit launcher to succeed"
        );

        let mut fail_cmd = Command::new("/usr/bin/false");
        let err = run_launcher(&mut fail_cmd).expect_err("expected non-zero launcher to fail");
        assert!(
            err.contains("exited with status"),
            "unexpected error message: {err}"
        );
    }
}
