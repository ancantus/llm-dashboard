use crate::storage::presets::{GpuLayers, Preset};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tokio::sync::mpsc;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProcessState {
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct RuntimeStatus {
    pub state: ProcessState,
    pub active_run_id: Option<String>,
    pub active_preset_id: Option<String>,
    pub process_id: Option<u32>,
    pub message: Option<String>,
}

impl RuntimeStatus {
    pub fn stopped() -> Self {
        Self {
            state: ProcessState::Stopped,
            active_run_id: None,
            active_preset_id: None,
            process_id: None,
            message: None,
        }
    }

    pub fn starting(run_id: String, preset_id: String) -> Self {
        Self {
            state: ProcessState::Starting,
            active_run_id: Some(run_id),
            active_preset_id: Some(preset_id),
            process_id: None,
            message: None,
        }
    }

    pub fn running(run_id: String, preset_id: String, process_id: u32) -> Self {
        Self {
            state: ProcessState::Running,
            active_run_id: Some(run_id),
            active_preset_id: Some(preset_id),
            process_id: Some(process_id),
            message: None,
        }
    }

    pub fn stopping() -> Self {
        Self {
            state: ProcessState::Stopping,
            active_run_id: None,
            active_preset_id: None,
            process_id: None,
            message: None,
        }
    }

    pub fn failed(message: String) -> Self {
        Self {
            state: ProcessState::Failed,
            active_run_id: None,
            active_preset_id: None,
            process_id: None,
            message: Some(message),
        }
    }
}

#[derive(Clone)]
pub struct RuntimeManager {
    status: Arc<RwLock<RuntimeStatus>>,
    command_tx: Option<mpsc::UnboundedSender<RuntimeCommand>>,
    #[allow(dead_code)]
    database_url: Option<String>,
    #[allow(dead_code)]
    monitor_interval: Duration,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetConfig {
    pub alias: String,
    pub model: String,
    pub cache_dir: String,
    pub host: String,
    pub port: u16,
    pub context_size: i32,
    pub parallelism: i32,
    pub threads: Option<i32>,
    pub gpu_layers: GpuLayers,
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: u32,
    pub max_tokens: i32,
    pub repeat_penalty: f32,
    pub environment_variables: Vec<EnvironmentVariable>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EnvironmentVariable {
    pub name: String,
    pub value: String,
}

impl From<&Preset> for PresetConfig {
    fn from(preset: &Preset) -> Self {
        PresetConfig {
            alias: preset.name.clone(),
            model: preset.model.clone(),
            cache_dir: preset.cache_dir.clone(),
            host: preset.server_settings.host.clone(),
            port: preset.server_settings.port,
            context_size: preset.server_settings.context_size as i32,
            parallelism: preset.server_settings.parallelism,
            threads: preset.server_settings.threads.map(|t| t as i32),
            gpu_layers: preset.server_settings.gpu_layers.clone(),
            temperature: preset.api_defaults.temperature,
            top_p: preset.api_defaults.top_p,
            top_k: preset.api_defaults.top_k,
            max_tokens: preset.api_defaults.max_tokens,
            repeat_penalty: preset.api_defaults.repeat_penalty,
            environment_variables: preset
                .environment_variables
                .iter()
                .map(|ev| EnvironmentVariable {
                    name: ev.name.clone(),
                    value: ev.value.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum RuntimeCommand {
    Start {
        preset_id: String,
        run_id: String,
        config: Box<PresetConfig>,
    },
    Stop,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[allow(dead_code)]
struct PersistedState {
    active_run_id: Option<String>,
    active_preset_id: Option<String>,
    active_process_id: Option<u32>,
    last_config: Option<PersistedConfig>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedConfig {
    preset_id: String,
    run_id: String,
    config: PresetConfig,
}

impl RuntimeManager {
    pub fn new(database_url: Option<String>) -> (Self, mpsc::UnboundedSender<RuntimeCommand>) {
        let status = Arc::new(RwLock::new(RuntimeStatus::stopped()));
        let (tx, rx) = mpsc::unbounded_channel();

        // Spawn background worker with persistence and monitoring
        let status_clone = status.clone();
        let database_url_clone = database_url.clone();
        tokio::spawn(async move {
            Self::worker(rx, status_clone, database_url_clone).await;
        });

        (
            Self {
                status,
                command_tx: Some(tx.clone()),
                database_url,
                monitor_interval: Duration::from_secs(10),
            },
            tx,
        )
    }

    async fn worker(
        mut rx: mpsc::UnboundedReceiver<RuntimeCommand>,
        status: Arc<RwLock<RuntimeStatus>>,
        database_url: Option<String>,
    ) {
        let mut process: Option<std::process::Child> = None;
        let mut monitor_interval = tokio::time::interval(Duration::from_secs(10));
        let mut config_to_restore: Option<PersistedConfig> = None;

        // Try to restore previous state on startup
        if let Some(ref db_url) = database_url
            && let Some(restored) = Self::restore_state(db_url, status.clone()).await
        {
            config_to_restore = Some(restored);
        }

        // Restore previous process if there was a saved config
        if let Some(PersistedConfig {
            preset_id,
            run_id,
            config,
        }) = config_to_restore
        {
            let mut s = status.write().await;
            *s = RuntimeStatus::starting(run_id.clone(), preset_id.clone());

            match launch_process_from_config(&config) {
                Ok(child) => {
                    let pid = child.id();
                    process = Some(child);
                    let new_status = RuntimeStatus::running(run_id, preset_id.clone(), pid);
                    *s = new_status;
                }
                Err(e) => {
                    *s = RuntimeStatus::failed(e);
                    process = None;
                }
            }
        }

        while let Some(cmd) = rx.recv().await {
            match cmd {
                RuntimeCommand::Start {
                    preset_id,
                    run_id,
                    config,
                } => {
                    let mut s = status.write().await;
                    *s = RuntimeStatus::starting(run_id.clone(), preset_id.clone());

                    match launch_process_from_config(&config) {
                        Ok(child) => {
                            let pid = child.id();
                            process = Some(child);
                            let new_status =
                                RuntimeStatus::running(run_id.clone(), preset_id.clone(), pid);
                            *s = new_status;

                            // Persist the running state
                            if let Some(ref db_url) = database_url
                                && let Err(e) = Self::persist_running_state(
                                    db_url, &preset_id, &run_id, &config,
                                )
                                .await
                            {
                                eprintln!("Failed to persist runtime state: {}", e);
                            }
                        }
                        Err(e) => {
                            *s = RuntimeStatus::failed(e);
                            process = None;
                        }
                    }
                }
                RuntimeCommand::Stop => {
                    let mut s = status.write().await;
                    *s = RuntimeStatus::stopping();

                    if let Some(mut child) = process.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }

                    // Clear persisted state on stop
                    if let Some(ref db_url) = database_url
                        && let Err(e) = Self::clear_persisted_state(db_url).await
                    {
                        eprintln!("Failed to clear persisted runtime state: {}", e);
                    }

                    *s = RuntimeStatus::stopped();
                }
            }

            // Periodic process monitoring
            monitor_interval.tick().await;
            if let Some(ref mut child) = process
                && let Some(exit_status) = child.try_wait().ok().flatten()
            {
                let exit_code = exit_status.code();
                eprintln!("Process exited with code: {:?}", exit_code);

                let mut s = status.write().await;
                *s = RuntimeStatus::stopped();
                process = None;

                // Attempt to restart if it was a normal run (not explicit stop)
                if let Some(ref db_url) = database_url
                    && let Some(restored) =
                        Self::restore_state_from_db(db_url, status.clone()).await
                {
                    eprintln!("Restarting process after crash...");
                    match launch_process_from_config(&restored.config) {
                        Ok(restart_child) => {
                            let pid = restart_child.id();
                            process = Some(restart_child);
                            let new_status = RuntimeStatus::running(
                                restored.run_id.clone(),
                                restored.preset_id.clone(),
                                pid,
                            );
                            *s = new_status;

                            // Re-persist the state
                            if let Some(ref db_url) = database_url
                                && let Err(e) = Self::persist_running_state(
                                    db_url,
                                    &restored.preset_id,
                                    &restored.run_id,
                                    &restored.config,
                                )
                                .await
                            {
                                eprintln!(
                                    "Failed to re-persist runtime state after restart: {}",
                                    e
                                );
                            }
                        }
                        Err(e) => {
                            *s = RuntimeStatus::failed(format!("Failed to restart process: {}", e));
                        }
                    }
                }
            }
        }
    }

    async fn restore_state(
        db_url: &str,
        _status: Arc<RwLock<RuntimeStatus>>,
    ) -> Option<PersistedConfig> {
        use sqlx::sqlite::SqlitePoolOptions;

        let pool = match SqlitePoolOptions::new()
            .max_connections(1)
            .connect(db_url)
            .await
        {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Failed to connect to database for state restoration: {}", e);
                return None;
            }
        };

        let key = "last_config";
        let result = sqlx::query("SELECT value_json FROM runtime_state WHERE key = ?")
            .bind(key)
            .fetch_optional(&pool)
            .await
            .ok()?;

        match result {
            Some(row) => {
                let value_json: String = row.get("value_json");
                let value: Option<PersistedConfig> = serde_json::from_str(&value_json).ok()?;
                value
            }
            None => None,
        }
    }

    async fn restore_state_from_db(
        db_url: &str,
        _status: Arc<RwLock<RuntimeStatus>>,
    ) -> Option<PersistedConfig> {
        use sqlx::sqlite::SqlitePoolOptions;

        let pool = match SqlitePoolOptions::new()
            .max_connections(1)
            .connect(db_url)
            .await
        {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Failed to connect to database for crash recovery: {}", e);
                return None;
            }
        };

        let key = "last_config";
        let result = sqlx::query("SELECT value_json FROM runtime_state WHERE key = ?")
            .bind(key)
            .fetch_optional(&pool)
            .await
            .ok()?;

        match result {
            Some(row) => {
                let value_json: String = row.get("value_json");
                let value: Option<PersistedConfig> = serde_json::from_str(&value_json).ok()?;
                value
            }
            None => None,
        }
    }

    async fn persist_running_state(
        db_url: &str,
        preset_id: &str,
        run_id: &str,
        config: &PresetConfig,
    ) -> Result<(), String> {
        use sqlx::sqlite::SqlitePoolOptions;

        let pool = match SqlitePoolOptions::new()
            .max_connections(1)
            .connect(db_url)
            .await
        {
            Ok(p) => p,
            Err(e) => return Err(format!("Failed to connect to database: {}", e)),
        };

        let persisted = PersistedConfig {
            preset_id: preset_id.to_string(),
            run_id: run_id.to_string(),
            config: config.clone(),
        };

        let value_json = serde_json::to_string(&persisted)
            .map_err(|e| format!("Failed to serialize config: {}", e))?;

        // Delete and re-insert to handle upsert
        sqlx::query("DELETE FROM runtime_state WHERE key = ?")
            .bind("last_config")
            .execute(&pool)
            .await
            .ok();

        sqlx::query("INSERT INTO runtime_state (key, value_json) VALUES (?, ?)")
            .bind("last_config")
            .bind(&value_json)
            .execute(&pool)
            .await
            .map_err(|e| format!("Failed to persist state: {}", e))?;

        Ok(())
    }

    async fn clear_persisted_state(db_url: &str) -> Result<(), String> {
        use sqlx::sqlite::SqlitePoolOptions;

        let pool = match SqlitePoolOptions::new()
            .max_connections(1)
            .connect(db_url)
            .await
        {
            Ok(p) => p,
            Err(e) => return Err(format!("Failed to connect to database: {}", e)),
        };

        sqlx::query("DELETE FROM runtime_state WHERE key = 'last_config'")
            .execute(&pool)
            .await
            .map_err(|e| format!("Failed to clear state: {}", e))?;

        Ok(())
    }
}

fn launch_process_from_config(config: &PresetConfig) -> Result<std::process::Child, String> {
    use std::process::Command;

    // `llama` is expected to be on PATH; the dashboard does not track
    // executables or model files. A missing model is downloaded by
    // llama.cpp into LLAMA_CACHE.
    let mut cmd = Command::new("llama");
    cmd.arg("serve");
    if !config.model.is_empty() {
        cmd.arg("-hf").arg(&config.model);
    }
    if !config.alias.is_empty() {
        cmd.arg("--alias").arg(&config.alias);
    }
    cmd.arg("--host").arg(&config.host);
    cmd.arg("--port").arg(config.port.to_string());
    cmd.arg("--temp").arg(config.temperature.to_string());
    cmd.arg("--top-k").arg(config.top_k.to_string());
    cmd.arg("--top-p").arg(config.top_p.to_string());
    cmd.arg("--repeat-penalty")
        .arg(config.repeat_penalty.to_string());
    if config.max_tokens >= 0 {
        cmd.arg("--predict").arg(config.max_tokens.to_string());
    }

    if config.context_size > 0 {
        cmd.arg("--ctx-size").arg(config.context_size.to_string());
    }

    if config.parallelism >= 0 {
        cmd.arg("--parallel").arg(config.parallelism.to_string());
    }

    if let Some(threads) = config.threads {
        cmd.arg("--threads").arg(threads.to_string());
    }

    match config.gpu_layers {
        GpuLayers::Auto => {}
        GpuLayers::All => {
            cmd.arg("--gpu-layers").arg("-1");
        }
        GpuLayers::Count(count) => {
            cmd.arg("--gpu-layers").arg(count.to_string());
        }
    }

    // Set environment variables
    for env_var in &config.environment_variables {
        cmd.env(&env_var.name, &env_var.value);
    }
    if !config.cache_dir.is_empty() {
        cmd.env("LLAMA_CACHE", &config.cache_dir);
    }

    cmd.spawn()
        .map_err(|e| format!("Failed to spawn process: {}", e))
}

impl RuntimeManager {
    pub async fn get_status(&self) -> RuntimeStatus {
        self.status.read().await.clone()
    }

    pub fn send_start(
        &self,
        preset_id: String,
        run_id: String,
        config: PresetConfig,
    ) -> Result<(), String> {
        self.command_tx
            .as_ref()
            .ok_or_else(|| "Runtime not initialized".to_string())?
            .send(RuntimeCommand::Start {
                preset_id,
                run_id,
                config: Box::new(config),
            })
            .map_err(|e| format!("Failed to send start command: {}", e))
    }

    pub fn send_stop(&self) -> Result<(), String> {
        self.command_tx
            .as_ref()
            .ok_or_else(|| "Runtime not initialized".to_string())?
            .send(RuntimeCommand::Stop)
            .map_err(|e| format!("Failed to send stop command: {}", e))
    }
}

impl Default for RuntimeManager {
    fn default() -> Self {
        let (manager, _) = Self::new(None);
        manager
    }
}
