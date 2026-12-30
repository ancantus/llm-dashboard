mod api;
pub mod catalog;
pub mod config;
pub mod logging;
pub mod metrics;
pub mod runtime;
pub mod storage;
pub mod telemetry;

use std::error::Error;

use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut config = config::AppConfig::from_env()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    match config.apply_cli_args(&args) {
        Ok(true) => return Ok(()),
        Ok(false) => {}
        Err(error) => {
            eprintln!("error: {error}\n");
            let _ = config::write_usage(&mut std::io::stderr().lock());
            std::process::exit(2);
        }
    }
    let database_path = storage::database_path()?;
    let database = storage::connect(database_path.clone()).await?;
    let log_dir = metrics::default_log_directory()?;
    let (runtime_manager, _command_tx) = runtime::RuntimeManager::new(
        Some(database_path.to_string_lossy().to_string()),
        log_dir.clone(),
        config.verbose(),
    );
    metrics::spawn_collector(
        database.clone(),
        runtime_manager.clone(),
        config.llama_host().to_string(),
        config.llama_port(),
        config.metrics_interval(),
        log_dir.clone(),
    );
    let listener = TcpListener::bind(config.listen_address()).await?;
    let app = api::router(database, runtime_manager, &config, log_dir);

    let cache_suffix = if config.llama_cache_dir().is_empty() {
        String::new()
    } else {
        format!(" · cache {}", config.llama_cache_dir())
    };
    println!(
        "llm-dashboard listening on http://{}/ (llama serve on {}:{}{})",
        listener.local_addr()?,
        config.llama_host(),
        config.llama_port(),
        cache_suffix
    );
    axum::serve(listener, app).await?;
    Ok(())
}
