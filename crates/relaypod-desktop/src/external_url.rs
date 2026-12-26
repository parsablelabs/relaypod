use std::process::{Command, Stdio};
use tauri::Url;

/// Validates that `raw` is an external `http://` or `https://` URL with a host.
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
        run_launcher(Command::new("open").arg(url))
    }

    #[cfg(target_os = "linux")]
    {
        run_launcher(Command::new("xdg-open").arg(url))
    }

    #[cfg(target_os = "windows")]
    {
        run_launcher(Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]))
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = url;
        Err("opening external URLs is not supported on this platform".to_string())
    }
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
    fn validates_http_and_https_urls() {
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
        for invalid in [
            "",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,<h1>hi</h1>",
            "mailto:user@example.com",
            "ftp://example.com/file",
            "https://",
        ] {
            assert!(
                validate_external_http_url(invalid).is_err(),
                "expected invalid URL to be rejected: {invalid:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn reaps_launcher_and_reports_exit_status() {
        assert!(run_launcher(&mut Command::new("/usr/bin/true")).is_ok());
        let err = run_launcher(&mut Command::new("/usr/bin/false"))
            .expect_err("expected non-zero launcher to fail");
        assert!(
            err.contains("exited with status"),
            "unexpected error: {err}"
        );
    }
}
