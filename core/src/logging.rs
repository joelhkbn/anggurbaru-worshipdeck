use crate::error::AppResult;
use crate::paths::DataPaths;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

pub fn init(paths: &DataPaths) -> AppResult<()> {
    let file_appender = tracing_appender::rolling::daily(&paths.logs_dir, "worship-deck.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    Box::leak(Box::new(guard));

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,worship_core=debug,eframe=warn,wgpu=warn"));

    let result = tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(non_blocking)
                .with_ansi(false),
        )
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .try_init();

    if result.is_ok() {
        std::panic::set_hook(Box::new(|info| {
            tracing::error!("PANIC: {info}");
            eprintln!("PANIC: {info}");
        }));
        tracing::info!(log_dir = %paths.logs_dir.display(), "Logging initialized");
    }
    Ok(())
}
