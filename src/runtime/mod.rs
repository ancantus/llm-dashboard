use crate::storage::presets::{GpuLayers, Preset};
use serde::Serialize;
use std::process::Command;
use std::sync::Arc;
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
}

#[derive(Clone, Debug)]
pub struct PresetConfig {
    pub executable: String,
    pub model_path: String,
    pub host: String,
    pub port: u16,
    pub context_size: i32,
    pub parallelism: i32,
    pub threads: Option<i32>,
    pub gpu_layers: GpuLayers,
    pub environment_variables: Vec<EnvironmentVariable>,
}

#[derive(Clone, Debug)]
pub struct EnvironmentVariable {
    pub name: String,
    pub value: String,
}

impl From<&Preset> for PresetConfig {
    fn from(preset: &Preset) -> Self {
        PresetConfig {
            executable: preset.server_executable.clone(),
            model_path: preset.model_path.clone(),
            host: preset.server_settings.host.clone(),
            port: preset.server_settings.port,
            context_size: preset.server_settings.context_size as i32,
            parallelism: preset.server_settings.parallelism as i32,
            threads: preset.server_settings.threads.map(|t| t as i32),
            gpu_layers: preset.server_settings.gpu_layers.clone(),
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
        config: PresetConfig,
    },
    Stop,
}

impl RuntimeManager {
    pub fn new() -> (Self, mpsc::UnboundedSender<RuntimeCommand>) {
        let status = Arc::new(RwLock::new(RuntimeStatus::stopped()));
        let (tx, rx) = mpsc::unbounded_channel();

        // Spawn background worker
        let status_clone = status.clone();
        tokio::spawn(async move {
            Self::worker(rx, status_clone).await;
        });

        (
            Self {
                status,
                command_tx: Some(tx.clone()),
            },
            tx,
        )
    }

    async fn worker(
        mut rx: mpsc::UnboundedReceiver<RuntimeCommand>,
        status: Arc<RwLock<RuntimeStatus>>,
    ) {
        let mut process: Option<std::process::Child> = None;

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
                            let new_status = RuntimeStatus::running(run_id, preset_id.clone(), pid);
                            *s = new_status;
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

                    *s = RuntimeStatus::stopped();
                }
            }
        }
    }
}

fn launch_process_from_config(config: &PresetConfig) -> Result<std::process::Child, String> {
    let executable = &config.executable;
    let model_path = &config.model_path;

    let mut cmd = Command::new(executable);
    cmd.arg("-m").arg(model_path);
    cmd.arg("--host").arg(&config.host);
    cmd.arg("--port").arg(config.port.to_string());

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
        GpuLayers::Auto => {
            cmd.arg("--gpu-layers");
        }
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
                config,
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
        let (manager, _) = Self::new();
        manager
    }
}
