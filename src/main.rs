mod api;
pub mod config;
pub mod metrics;
pub mod runtime;
pub mod storage;
pub mod telemetry;

use std::error::Error;

use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config = config::AppConfig::from_env()?;
    let database_path = storage::database_path()?;
    let database = storage::connect(database_path.clone()).await?;
    let (runtime_manager, _command_tx) =
        runtime::RuntimeManager::new(Some(database_path.to_string_lossy().to_string()));
    let listener = TcpListener::bind(config.listen_address()).await?;
    let app = api::router(database, runtime_manager, &config);

    println!(
        "llm-dashboard listening on http://{}/",
        listener.local_addr()?
    );
    axum::serve(listener, app).await?;
    Ok(())
}
