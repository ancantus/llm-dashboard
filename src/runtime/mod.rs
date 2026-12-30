use crate::metrics;
use crate::storage::presets::{CliParam, Preset};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::sync::{Mutex, RwLock};
use tokio::task::JoinHandle;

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

/// How many recent model output lines the dashboard keeps in memory
/// for the live output panel. The daily model log on disk is the
/// durable record. The buffer is not restored across restarts.
const OUTPUT_BUFFER_CAPACITY: usize = 1000;

/// One line of model stdout or stderr, with a sequence number that
/// increases monotonically for the life of the process. Clients poll
/// with the last sequence they saw to fetch only new lines.
#[derive(Clone, Debug, Serialize)]
pub struct OutputLine {
    pub seq: u64,
    pub timestamp: String,
    pub stream: String,
    pub text: String,
}

struct OutputBuffer {
    lines: VecDeque<OutputLine>,
    next_seq: u64,
}

impl OutputBuffer {
    fn new() -> Self {
        Self {
            lines: VecDeque::new(),
            // Sequence numbers start at 1 so a client polling with
            // `after=0` receives the first line.
            next_seq: 1,
        }
    }

    fn push(&mut self, stream: &str, text: &str, timestamp_ms: i64) -> OutputLine {
        let line = OutputLine {
            seq: self.next_seq,
            timestamp: metrics::format_timestamp_ms(timestamp_ms),
            stream: stream.to_string(),
            text: text.to_string(),
        };
        self.next_seq += 1;
        self.lines.push_back(line.clone());
        while self.lines.len() > OUTPUT_BUFFER_CAPACITY {
            self.lines.pop_front();
        }
        line
    }
}

#[derive(Clone)]
pub struct RuntimeManager {
    status: Arc<RwLock<RuntimeStatus>>,
    command_tx: Option<mpsc::UnboundedSender<RuntimeCommand>>,
    output: Arc<Mutex<OutputBuffer>>,
    #[allow(dead_code)]
    database_url: Option<String>,
    #[allow(dead_code)]
    monitor_interval: Duration,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetConfig {
    pub alias: String,
    pub model: String,
    // Host-level settings, filled in from dashboard configuration at start.
    pub cache_dir: String,
    pub host: String,
    pub port: u16,
    pub cli_params: Vec<CliParam>,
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
            cache_dir: String::new(),
            host: String::new(),
            port: 0,
            cli_params: preset.cli_params.clone(),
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
    pub fn new(
        database_url: Option<String>,
        log_dir: PathBuf,
    ) -> (Self, mpsc::UnboundedSender<RuntimeCommand>) {
        let status = Arc::new(RwLock::new(RuntimeStatus::stopped()));
        let output = Arc::new(Mutex::new(OutputBuffer::new()));
        let (tx, rx) = mpsc::unbounded_channel();

        // Spawn background worker with persistence and monitoring
        let status_clone = status.clone();
        let database_url_clone = database_url.clone();
        let output_clone = output.clone();
        tokio::spawn(async move {
            Self::worker(rx, status_clone, database_url_clone, log_dir, output_clone).await;
        });

        (
            Self {
                status,
                command_tx: Some(tx.clone()),
                output,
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
        log_dir: PathBuf,
        output: Arc<Mutex<OutputBuffer>>,
    ) {
        let log_writer = Arc::new(Mutex::new(DailyTextLog::new(log_dir)));
        let mut pumps: Vec<JoinHandle<()>> = Vec::new();
        let mut process: Option<tokio::process::Child> = None;
        let mut active: Option<PersistedConfig> = None;
        let mut restart_attempts: u32 = 0;
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        tick.tick().await; // consume the immediate first tick

        // Restore the previous run, if any.
        if let Some(ref db_url) = database_url
            && let Some(restored) = Self::restore_state(db_url, status.clone()).await
        {
            active = Some(restored.clone());
            if let Err(e) = begin_start(
                &status,
                &mut process,
                &mut pumps,
                &log_writer,
                &output,
                &restored,
            )
            .await
            {
                eprintln!("Failed to restore previous run: {e}");
                set_status(&status, RuntimeStatus::failed(e)).await;
            }
        }

        loop {
            tokio::select! {
                maybe_cmd = rx.recv() => {
                    match maybe_cmd {
                        Some(RuntimeCommand::Start {
                            preset_id,
                            run_id,
                            config,
                        }) => {
                            restart_attempts = 0;
                            let persisted = PersistedConfig {
                                preset_id: preset_id.clone(),
                                run_id: run_id.clone(),
                                config: (*config).clone(),
                            };
                            match begin_start(
                                &status,
                                &mut process,
                                &mut pumps,
                                &log_writer,
                                &output,
                                &persisted,
                            )
                            .await
                            {
                                Ok(()) => {
                                    active = Some(persisted.clone());
                                    if let Some(ref db_url) = database_url
                                        && let Err(e) = Self::persist_running_state(
                                            db_url,
                                            &preset_id,
                                            &run_id,
                                            &persisted.config,
                                        )
                                        .await
                                    {
                                        eprintln!("Failed to persist runtime state: {e}");
                                    }
                                }
                                Err(e) => {
                                    active = None;
                                    set_status(&status, RuntimeStatus::failed(e)).await;
                                }
                            }
                        }
                        Some(RuntimeCommand::Stop) => {
                            restart_attempts = 0;
                            active = None;
                            set_status(&status, RuntimeStatus::stopping()).await;
                            shutdown(&mut process, &mut pumps).await;
                            if let Some(ref db_url) = database_url
                                && let Err(e) = Self::clear_persisted_state(db_url).await
                            {
                                eprintln!("Failed to clear persisted runtime state: {e}");
                            }
                            set_status(&status, RuntimeStatus::stopped()).await;
                        }
                        None => break,
                    }
                }
                _ = tick.tick() => {
                    // Monitoring runs on the tick, independent of commands.
                    let exited_code = match process.as_mut() {
                        Some(child) => match child.try_wait() {
                            Ok(Some(exit)) => Some(exit.code()),
                            Ok(None) => None,
                            Err(_) => Some(None),
                        },
                        None => None,
                    };
                    let state = status.read().await.state;
                    if exited_code.is_some()
                        && matches!(state, ProcessState::Starting | ProcessState::Running)
                    {
                        process = None;
                        if restart_attempts < 3 {
                            restart_attempts += 1;
                            if let Some(persisted) = active.clone() {
                                eprintln!(
                                    "llama serve exited (code {exited_code:?}); restarting (attempt {restart_attempts}/3)..."
                                );
                                if let Err(e) = begin_start(
                                    &status,
                                    &mut process,
                                    &mut pumps,
                                    &log_writer,
                                    &output,
                                    &persisted,
                                )
                                .await
                                {
                                    set_status(&status, RuntimeStatus::failed(e)).await;
                                }
                            }
                        } else {
                            eprintln!(
                                "llama serve exited (code {exited_code:?}); giving up after {restart_attempts} restarts"
                            );
                            set_status(
                                &status,
                                RuntimeStatus::failed(format!(
                                    "llama serve exited with code {exited_code:?}"
                                )),
                            )
                            .await;
                            active = None;
                            if let Some(ref db_url) = database_url {
                                let _ = Self::clear_persisted_state(db_url).await;
                            }
                        }
                    } else if state == ProcessState::Starting
                        && let Some(persisted) = &active
                        && llama_healthy(&persisted.config.host, persisted.config.port).await
                    {
                        let pid = process
                            .as_ref()
                            .and_then(|child| child.id())
                            .unwrap_or(0);
                        set_status(
                            &status,
                            RuntimeStatus::running(
                                persisted.run_id.clone(),
                                persisted.preset_id.clone(),
                                pid,
                            ),
                        )
                        .await;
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

async fn set_status(status: &Arc<RwLock<RuntimeStatus>>, new_status: RuntimeStatus) {
    *status.write().await = new_status;
}

/// Starts (or restarts) the llama service with the configured host/port and
/// spawns `llama serve` for the model. Status becomes `running` only once
/// the health check passes on a monitoring tick.
async fn begin_start(
    status: &Arc<RwLock<RuntimeStatus>>,
    process: &mut Option<tokio::process::Child>,
    pumps: &mut Vec<JoinHandle<()>>,
    log_writer: &Arc<Mutex<DailyTextLog>>,
    output: &Arc<Mutex<OutputBuffer>>,
    persisted: &PersistedConfig,
) -> Result<(), String> {
    set_status(
        status,
        RuntimeStatus::starting(persisted.run_id.clone(), persisted.preset_id.clone()),
    )
    .await;
    if let Some(mut old) = process.take() {
        let _ = old.kill().await;
        let _ = old.wait().await;
    }
    drain_pumps(pumps).await;
    ensure_service(&persisted.config).await?;
    let (child, child_pumps) = spawn_model(&persisted.config, log_writer.clone(), output.clone())?;
    *process = Some(child);
    pumps.extend(child_pumps);
    Ok(())
}

async fn shutdown(process: &mut Option<tokio::process::Child>, pumps: &mut Vec<JoinHandle<()>>) {
    stop_service().await;
    if let Some(mut child) = process.take() {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
    drain_pumps(pumps).await;
}

/// Waits briefly for output pump tasks to flush after the child exits.
/// A task that outlives the timeout is detached and ends at pipe EOF.
async fn drain_pumps(pumps: &mut Vec<JoinHandle<()>>) {
    for handle in pumps.drain(..) {
        let _ = tokio::time::timeout(Duration::from_secs(2), handle).await;
    }
}

/// Runs a short-lived `llama` command and returns (success, stderr).
/// Stderr goes to a temp file, not a pipe: `llama service start` daemonizes
/// a child that inherits stdio, so a piped output() would wait for EOF from
/// the daemon forever instead of returning when the command exits.
async fn run_llama_command(args: &[String], cache_dir: &str) -> Result<(bool, String), String> {
    let stderr_path =
        std::env::temp_dir().join(format!("llm-dashboard-llama-{}.log", uuid::Uuid::new_v4()));
    let stderr_file = std::fs::File::create(&stderr_path).map_err(|e| {
        format!(
            "failed to create temp log for `llama {}`: {e}",
            args.join(" ")
        )
    })?;
    let mut cmd = tokio::process::Command::new("llama");
    cmd.args(args);
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(stderr_file);
    if !cache_dir.is_empty() {
        cmd.env("LLAMA_CACHE", cache_dir);
    }
    let status = cmd
        .status()
        .await
        .map_err(|e| format!("failed to run `llama {}`: {e}", args.join(" ")))?;
    let stderr = std::fs::read_to_string(&stderr_path).unwrap_or_default();
    let _ = std::fs::remove_file(&stderr_path);
    Ok((status.success(), stderr.trim().to_string()))
}

/// The dashboard owns the single llama service: restart it so host/port
/// always match the current host configuration, then let `llama serve`
/// attach the model to it.
async fn ensure_service(config: &PresetConfig) -> Result<(), String> {
    let _ = run_llama_command(
        &["service".to_string(), "stop".to_string()],
        &config.cache_dir,
    )
    .await;
    let args = vec![
        "service".to_string(),
        "start".to_string(),
        "--host".to_string(),
        config.host.clone(),
        "--port".to_string(),
        config.port.to_string(),
    ];
    let (success, stderr) = run_llama_command(&args, &config.cache_dir).await?;
    if success {
        Ok(())
    } else {
        Err(format!("`llama service start` failed: {stderr}"))
    }
}

async fn stop_service() {
    let _ = run_llama_command(&["service".to_string(), "stop".to_string()], "").await;
}

fn spawn_model(
    config: &PresetConfig,
    log_writer: Arc<Mutex<DailyTextLog>>,
    output: Arc<Mutex<OutputBuffer>>,
) -> Result<(tokio::process::Child, Vec<JoinHandle<()>>), String> {
    use tokio::process::Command;

    // `llama` is expected on PATH. The background service owns host/port;
    // this process registers the model and holds its log stream. A missing
    // model is downloaded by llama.cpp into LLAMA_CACHE. Stdout and stderr
    // are piped to pump tasks that echo them to the dashboard terminal
    // and append them to the daily model log.
    let mut cmd = Command::new("llama");
    cmd.arg("serve");
    if !config.model.is_empty() {
        cmd.arg("-hf").arg(&config.model);
    }
    if !config.alias.is_empty() {
        cmd.arg("--alias").arg(&config.alias);
    }
    let mut has_metrics_flag = false;
    for param in &config.cli_params {
        if param.flag == "--metrics" {
            has_metrics_flag = true;
        }
        cmd.arg(&param.flag);
        if let Some(value) = &param.value
            && !value.is_empty()
        {
            cmd.arg(value);
        }
    }
    if !has_metrics_flag {
        // The metrics collector scrapes this endpoint while the run is up.
        cmd.arg("--metrics");
    }
    for env_var in &config.environment_variables {
        cmd.env(&env_var.name, &env_var.value);
    }
    if !config.cache_dir.is_empty() {
        cmd.env("LLAMA_CACHE", &config.cache_dir);
    }
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to start `llama serve`: {e}"))?;
    let mut pumps = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        pumps.push(spawn_log_pump(
            stdout,
            "stdout",
            log_writer.clone(),
            output.clone(),
        ));
    }
    if let Some(stderr) = child.stderr.take() {
        pumps.push(spawn_log_pump(stderr, "stderr", log_writer, output));
    }
    Ok((child, pumps))
}

/// Copies one child output stream line by line to the dashboard terminal,
/// the in memory output buffer behind the live output panel, and the
/// daily model log, so the child never blocks on a full pipe.
fn spawn_log_pump<R>(
    reader: R,
    stream: &'static str,
    log_writer: Arc<Mutex<DailyTextLog>>,
    output: Arc<Mutex<OutputBuffer>>,
) -> JoinHandle<()>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = tokio::io::BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if stream == "stderr" {
                eprintln!("{line}");
            } else {
                println!("{line}");
            }
            let timestamp_ms = metrics::now_unix_ms();
            if !line.trim().is_empty() {
                output.lock().await.push(stream, &line, timestamp_ms);
            }
            log_writer
                .lock()
                .await
                .write_line(stream, &line, timestamp_ms)
                .await;
        }
    })
}

/// Appends model output to `model-<date>.log` in the log directory,
/// rotating the file when the UTC date changes and pruning old files.
struct DailyTextLog {
    dir: PathBuf,
    date: Option<String>,
    file: Option<tokio::fs::File>,
}

impl DailyTextLog {
    fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            date: None,
            file: None,
        }
    }

    async fn write_line(&mut self, stream: &str, line: &str, timestamp_ms: i64) {
        if line.trim().is_empty() {
            return;
        }
        let today = metrics::date_string_ms(timestamp_ms);
        if self.date.as_deref() != Some(today.as_str()) {
            metrics::prune_old_logs(&self.dir, &today);
            self.date = Some(today.clone());
            self.file = None;
            if let Err(error) = tokio::fs::create_dir_all(&self.dir).await {
                eprintln!(
                    "failed to create log directory {}: {error}",
                    self.dir.display()
                );
                return;
            }
            let path = self.dir.join(metrics::model_log_filename(&today));
            match tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .await
            {
                Ok(file) => self.file = Some(file),
                Err(error) => {
                    eprintln!("failed to open model log {}: {error}", path.display());
                    return;
                }
            }
        }
        if let Some(file) = self.file.as_mut() {
            let text = format!(
                "{} [{stream}] {line}\n",
                metrics::format_timestamp_ms(timestamp_ms)
            );
            if let Err(error) = file.write_all(text.as_bytes()).await {
                eprintln!("failed to write model log: {error}");
            } else if let Err(error) = file.flush().await {
                eprintln!("failed to flush model log: {error}");
            }
        }
    }
}

async fn llama_healthy(host: &str, port: u16) -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let connect_host = if host == "0.0.0.0" || host == "::" {
        "127.0.0.1"
    } else {
        host
    };
    let mut stream = match tokio::time::timeout(
        Duration::from_millis(500),
        tokio::net::TcpStream::connect((connect_host, port)),
    )
    .await
    {
        Ok(Ok(stream)) => stream,
        _ => return false,
    };
    if stream
        .write_all(b"GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n")
        .await
        .is_err()
    {
        return false;
    }
    let mut buffer = [0u8; 512];
    match stream.read(&mut buffer).await {
        Ok(count) if count > 0 => String::from_utf8_lossy(&buffer[..count]).contains(" 200"),
        _ => false,
    }
}

impl RuntimeManager {
    pub async fn get_status(&self) -> RuntimeStatus {
        self.status.read().await.clone()
    }

    /// Returns buffered output lines with a sequence number above
    /// `after`, oldest first. When `after` predates the retained
    /// buffer, every retained line is returned.
    pub async fn output_after(&self, after: u64) -> Vec<OutputLine> {
        self.output
            .lock()
            .await
            .lines
            .iter()
            .filter(|line| line.seq > after)
            .cloned()
            .collect()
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
        let (manager, _) = Self::new(None, std::env::temp_dir().join("llm-dashboard-logs"));
        manager
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_buffer_assigns_sequences_and_evicts_oldest() {
        let mut buffer = OutputBuffer::new();
        for index in 0..(OUTPUT_BUFFER_CAPACITY + 5) {
            buffer.push("stdout", &format!("line {index}"), index as i64);
        }
        assert_eq!(buffer.lines.len(), OUTPUT_BUFFER_CAPACITY);
        let first = buffer.lines.front().expect("buffer keeps newest lines");
        assert_eq!(first.seq, 6);
        assert_eq!(first.text, "line 5");
        assert_eq!(first.timestamp, "1970-01-01T00:00:00.005Z");
        let last = buffer.lines.back().expect("buffer has a last line");
        assert_eq!(last.seq, (OUTPUT_BUFFER_CAPACITY + 5) as u64);
    }
}
