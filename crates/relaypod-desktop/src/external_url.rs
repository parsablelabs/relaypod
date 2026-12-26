use std::process::Command;
use tauri::Url;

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

/// Returns `true` when `url` is an internal RelayPod webview origin that may
/// navigate inside the desktop window.
pub(crate) fn is_internal_webview_url(url: &Url) -> bool {
    match url.scheme() {
        "tauri" | "about" => true,
        "http" | "https" if url.host_str() == Some("tauri.localhost") => true,
        #[cfg(debug_assertions)]
        "http"
            if matches!(url.host_str(), Some("localhost" | "127.0.0.1"))
                && url.port() == Some(5173) =>
        {
            true
        }
        _ => false,
    }
}

/// Opens a validated `http://` or `https://` URL in the system's default browser.
pub(crate) fn open_external_url(raw: &str) -> Result<(), String> {
    let url = validate_external_http_url(raw)?;

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|err| format!("failed to open browser: {err}"))?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|err| format!("failed to open browser: {err}"))?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .spawn()
            .map_err(|err| format!("failed to open browser: {err}"))?;
        Ok(())
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = url;
        Err("opening external URLs is not supported on this platform".to_string())
    }
}

#[tauri::command]
pub(crate) async fn host_open_external_url(url: String) -> Result<(), String> {
    open_external_url(&url)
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
    fn classifies_internal_vs_external_webview_urls() {
        for internal in [
            "tauri://localhost/index.html",
            "http://tauri.localhost/index.html",
            "https://tauri.localhost/",
            "http://localhost:5173/",
            "http://127.0.0.1:5173/",
            "about:blank",
        ] {
            let parsed = Url::parse(internal).expect("parse internal url");
            assert!(
                is_internal_webview_url(&parsed),
                "expected internal URL to be allowed: {internal}"
            );
        }

        for external in [
            "https://github.com/parsablelabs/relaypod/issues/26",
            "http://example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
        ] {
            let parsed = Url::parse(external).expect("parse external url");
            assert!(
                !is_internal_webview_url(&parsed),
                "expected external/unsafe URL to be blocked: {external}"
            );
        }
    }
}
