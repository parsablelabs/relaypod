use std::path::Path;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{
    filter::filter_fn, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Layer,
};

const DIAGNOSTICS_TARGET: &str = "relaypod_diagnostics";

fn file_layer<S>(dir: &Path) -> Result<impl Layer<S>, tracing_appender::rolling::InitError>
where
    S: tracing::Subscriber + for<'span> tracing_subscriber::registry::LookupSpan<'span>,
{
    let writer = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("relaypod")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir)?;

    // Regular tracing and recent runtime entries can contain sensitive payloads.
    Ok(tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(writer)
        .with_filter(filter_fn(|metadata| {
            metadata.target() == DIAGNOSTICS_TARGET
        })))
}

pub fn init(dir: Result<&Path, &str>) {
    let console_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        "relaypod_desktop=info,relaypod_server=info,relaypod_runtime=info,relaypod_diagnostics=info"
            .into()
    });
    let file = match dir {
        Ok(path) => file_layer(path).map_err(|err| err.to_string()),
        Err(err) => Err(err.to_owned()),
    };
    if let Err(err) = &file {
        eprintln!("Could not initialize desktop log files: {err}");
    }

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_filter(console_filter))
        .with(file.ok())
        .init();
}

#[cfg(test)]
mod tests {
    use super::*;
    use relaypod_runtime::MultiWorkspaceRuntimeManager;

    #[test]
    fn startup_failure_survives_reopening_the_log_sink() {
        let directory = tempfile::tempdir().unwrap();
        let logs = directory.path().join("logs");
        let invalid_config = directory.path().join("invalid.yaml");
        std::fs::write(&invalid_config, "workspaces: [test-secret").unwrap();

        for _ in 0..2 {
            let subscriber = tracing_subscriber::registry().with(file_layer(&logs).unwrap());
            tracing::subscriber::with_default(subscriber, || {
                tracing::warn!(target: "relaypod_runtime", "raw agent output: test-secret");
                let mut runtime = MultiWorkspaceRuntimeManager::new(|_, _| {});
                runtime.start_or_reload("test-workspace", None, Some(invalid_config.clone()));
                assert!(runtime.snapshots()["test-workspace"].last_error.is_some());
            });
        }

        let log: String = std::fs::read_dir(logs)
            .unwrap()
            .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect();
        assert_eq!(
            log.matches("Failed to load runtime configuration").count(),
            2
        );
        assert!(log.contains("test-workspace"));
        assert!(!log.contains("test-secret"));
        assert!(!log.contains("raw agent output"));
    }
}
