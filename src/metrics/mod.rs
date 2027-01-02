use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use sysinfo::{
    Components, Disks, Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::{
    runtime::{ProcessState, RuntimeManager},
    storage::{SqlitePool, presets},
    telemetry::GpuSampler,
};

/// Default scrape interval. The dashboard config can override it with `--metrics-interval`.
pub const SCRAPE_INTERVAL: Duration = Duration::from_secs(5);

/// Daily log files older than this many days are deleted.
pub const LOG_RETENTION_DAYS: i64 = 7;

/// Retry delay after a failed scrape, so a model that is still loading
/// does not wait a full scrape interval for its first sample.
const FAILED_SCRAPE_RETRY: Duration = Duration::from_secs(5);

const POLL_INTERVAL: Duration = Duration::from_secs(1);
const MAX_METRICS_BODY_BYTES: usize = 4 * 1024 * 1024;

/// Metric names in log column order: llama.cpp Prometheus metrics followed
/// by host measurements. The llama.cpp names are prefixed on the wire.
pub const SELECTED_METRICS: &[&str] = &[
    "prompt_tokens_total",
    "prompt_tokens_cached_total",
    "prompt_seconds_total",
    "tokens_predicted_total",
    "tokens_predicted_seconds_total",
    "prompt_tokens_seconds",
    "predicted_tokens_seconds",
    "requests_processing",
    "requests_deferred",
    "n_tokens_max",
    "n_decode_total",
    "n_busy_slots_per_decode",
    "kv_preemptions_total",
    "kv_preempted_tokens_total",
    "system_cpu_usage_percent",
    "system_memory_used_bytes",
    "system_memory_total_bytes",
    "system_disk_read_bytes",
    "system_disk_written_bytes",
    "system_swap_used_bytes",
    "system_swap_total_bytes",
    "system_memory_available_bytes",
    "system_load_average_1m",
    "system_load_average_5m",
    "system_load_average_15m",
    "system_cpu_logical_cores",
    "system_cpu_max_core_usage_percent",
    "system_cpu_max_frequency_mhz",
    "system_cpu_min_frequency_mhz",
    "system_cpu_max_temperature_celsius",
    "system_disk_total_bytes",
    "system_disk_available_bytes",
    "system_disk_min_available_bytes",
    "system_disk_read_latency_ms",
    "system_disk_write_latency_ms",
    "system_disk_io_queue_depth",
    "system_disk_io_time_ms_total",
    "system_swap_in_pages_total",
    "system_swap_out_pages_total",
    "system_major_page_faults_total",
    "system_oom_kills_total",
    "process_cgroup_oom_kills_total",
    "system_memory_pressure_avg10_percent",
    "system_io_pressure_avg10_percent",
    "system_cpu_pressure_avg10_percent",
    "system_network_received_bytes",
    "system_network_transmitted_bytes",
    "system_network_received_packets",
    "system_network_transmitted_packets",
    "system_network_receive_errors",
    "system_network_transmit_errors",
    "process_cpu_usage_percent",
    "process_memory_rss_bytes",
    "process_virtual_memory_bytes",
    "process_disk_read_bytes",
    "process_disk_written_bytes",
    "process_uptime_seconds",
    "process_thread_count",
    "process_open_file_count",
    "process_count",
    "process_peak_rss_bytes",
    "process_page_faults_total",
    "process_major_page_faults_total",
    "process_restart_count",
    "process_last_exit_code",
    "llama_metrics_scrape_success",
    "llama_metrics_scrape_duration_ms",
    "llama_metrics_scrape_successes_total",
    "llama_metrics_scrape_failures_total",
    "gpu_utilization_percent",
    "gpu_memory_utilization_percent",
    "gpu_memory_used_bytes",
    "gpu_memory_total_bytes",
    "gpu_memory_free_bytes",
    "gpu_temperature_celsius",
    "gpu_power_watts",
    "gpu_clock_sm_mhz",
    "gpu_clock_memory_mhz",
    "gpu_fan_speed_percent",
    "gpu_throttle_reasons",
    "gpu_process_memory_used_bytes",
    "gpu_compute_process_count",
];

const LEGACY_METRICS: &[&str] = &[
    "prompt_tokens_total",
    "prompt_tokens_cached_total",
    "prompt_seconds_total",
    "tokens_predicted_total",
    "tokens_predicted_seconds_total",
    "prompt_tokens_seconds",
    "predicted_tokens_seconds",
    "requests_processing",
    "requests_deferred",
    "n_tokens_max",
    "n_decode_total",
    "n_busy_slots_per_decode",
    "kv_preemptions_total",
    "kv_preempted_tokens_total",
];

const OLDER_METRICS: &[&str] = &[
    "prompt_tokens_total",
    "prompt_tokens_cached_total",
    "prompt_seconds_total",
    "tokens_predicted_total",
    "tokens_predicted_seconds_total",
    "prompt_tokens_seconds",
    "predicted_tokens_seconds",
    "requests_processing",
    "requests_deferred",
    "n_tokens_max",
    "n_decode_total",
    "n_busy_slots_per_decode",
    "kv_preemptions_total",
    "kv_preempted_tokens_total",
    "system_cpu_usage_percent",
    "system_memory_used_bytes",
    "system_memory_total_bytes",
    "system_disk_read_bytes",
    "system_disk_written_bytes",
    "system_swap_used_bytes",
    "system_swap_total_bytes",
];

/// Column list of the `LLMMET03` log generation, kept so day files from
/// before GPU telemetry stay readable and migrate by prefix position.
const PREVIOUS_METRICS: &[&str] = &[
    "prompt_tokens_total",
    "prompt_tokens_cached_total",
    "prompt_seconds_total",
    "tokens_predicted_total",
    "tokens_predicted_seconds_total",
    "prompt_tokens_seconds",
    "predicted_tokens_seconds",
    "requests_processing",
    "requests_deferred",
    "n_tokens_max",
    "n_decode_total",
    "n_busy_slots_per_decode",
    "kv_preemptions_total",
    "kv_preempted_tokens_total",
    "system_cpu_usage_percent",
    "system_memory_used_bytes",
    "system_memory_total_bytes",
    "system_disk_read_bytes",
    "system_disk_written_bytes",
    "system_swap_used_bytes",
    "system_swap_total_bytes",
    "system_memory_available_bytes",
    "system_load_average_1m",
    "system_load_average_5m",
    "system_load_average_15m",
    "system_cpu_logical_cores",
    "system_cpu_max_core_usage_percent",
    "system_cpu_max_frequency_mhz",
    "system_cpu_min_frequency_mhz",
    "system_cpu_max_temperature_celsius",
    "system_disk_total_bytes",
    "system_disk_available_bytes",
    "system_disk_min_available_bytes",
    "system_disk_read_latency_ms",
    "system_disk_write_latency_ms",
    "system_disk_io_queue_depth",
    "system_disk_io_time_ms_total",
    "system_swap_in_pages_total",
    "system_swap_out_pages_total",
    "system_major_page_faults_total",
    "system_oom_kills_total",
    "process_cgroup_oom_kills_total",
    "system_memory_pressure_avg10_percent",
    "system_io_pressure_avg10_percent",
    "system_cpu_pressure_avg10_percent",
    "system_network_received_bytes",
    "system_network_transmitted_bytes",
    "system_network_received_packets",
    "system_network_transmitted_packets",
    "system_network_receive_errors",
    "system_network_transmit_errors",
    "process_cpu_usage_percent",
    "process_memory_rss_bytes",
    "process_virtual_memory_bytes",
    "process_disk_read_bytes",
    "process_disk_written_bytes",
    "process_uptime_seconds",
    "process_thread_count",
    "process_open_file_count",
    "process_count",
    "process_peak_rss_bytes",
    "process_page_faults_total",
    "process_major_page_faults_total",
    "process_restart_count",
    "process_last_exit_code",
    "llama_metrics_scrape_success",
    "llama_metrics_scrape_duration_ms",
    "llama_metrics_scrape_successes_total",
    "llama_metrics_scrape_failures_total",
];
// Append-only binary day log format.
//
// Each UTC day has three files beside the executable:
//   metrics-<date>.mlog  framed records (u32 length, u32 CRC32, payload)
//   metrics-<date>.idx   fixed size checkpoints for seeking by time
//   metrics-<date>.runs  run slot dictionary for the day file
// and model output has its own text log, model-<date>.log.
//
// Sample values are stored as trimmed XOR deltas against the previous
// sample of the same run. Counters barely move between scrapes, so most
// values take one or two bytes. A torn final record fails the length or
// CRC check and the writer truncates it on the next open.

const LEGACY_LOG_MAGIC: &[u8; 8] = b"LLMMET01";
const OLDER_LOG_MAGIC: &[u8; 8] = b"LLMMET02";
const PREVIOUS_LOG_MAGIC: &[u8; 8] = b"LLMMET03";
const LOG_MAGIC: &[u8; 8] = b"LLMMET04";
const RECORD_RUN_START: u8 = 1;
const RECORD_SAMPLE: u8 = 2;
const CHECKPOINT_INTERVAL_SAMPLES: usize = 256;
const IDX_ENTRY_SIZE: usize = 8 + 8 + 8 + SELECTED_METRICS.len() * 8;

/// One scraped sample. `values` aligns with `SELECTED_METRICS`.
/// A metric the endpoint did not expose is `None`, never zero.
#[derive(Clone, Debug, Serialize)]
pub struct MetricSample {
    pub timestamp: String,
    pub run_id: String,
    pub preset_name: String,
    pub values: Vec<Option<f64>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MetricsResponse {
    pub metrics: Vec<&'static str>,
    pub samples: Vec<MetricSample>,
}

#[derive(Clone, Debug)]
struct BinarySample {
    timestamp_ms: i64,
    run_id: String,
    preset_name: String,
    values: Vec<Option<f64>>,
}

pub fn default_log_directory() -> io::Result<PathBuf> {
    Ok(crate::config::executable_directory()?.join("logs"))
}

pub fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// Parses one Prometheus text body and returns the selected metric values
/// in `SELECTED_METRICS` order. Absent or unparsable metrics are `None`.
pub fn parse_metrics(body: &str) -> Vec<Option<f64>> {
    let mut values: Vec<_> = LEGACY_METRICS
        .iter()
        .map(|name| parse_metric(body, name))
        .collect();
    values.resize(SELECTED_METRICS.len(), None);
    values
}

fn parse_metric(body: &str, name: &str) -> Option<f64> {
    let prefix = format!("llamacpp:{name}");
    let aggregate = matches!(name, "requests_processing" | "requests_deferred");
    let mut total = 0.0;
    let mut found = false;
    for line in body.lines() {
        let Some(rest) = line.strip_prefix(&prefix) else {
            continue;
        };
        // Reject longer names that share this prefix, such as
        // `llamacpp:prompt_tokens_total_extra`.
        let rest = if let Some(after_labels) = rest.strip_prefix('{') {
            match after_labels.split_once('}') {
                Some((_, tail)) => tail,
                None => continue,
            }
        } else if rest.starts_with(char::is_whitespace) {
            rest
        } else {
            continue;
        };
        if let Some(token) = rest.split_whitespace().next()
            && let Ok(value) = token.parse::<f64>()
        {
            if aggregate {
                total += value;
                found = true;
            } else {
                return Some(value);
            }
        }
    }
    found.then_some(total)
}

/// Fetches `/metrics` from `host:port` with a raw TCP request,
/// following the pattern the runtime health check uses. Returns the
/// body on a 200 response. On failure the error string says what
/// failed, such as a refused connection, a timeout, or the HTTP
/// status the server answered with.
pub async fn fetch_metrics(host: &str, port: u16, model: &str) -> Result<String, String> {
    let connect_host = if host == "0.0.0.0" || host == "::" {
        "127.0.0.1"
    } else {
        host
    };
    let fetch = async {
        let mut stream = TcpStream::connect((connect_host, port))
            .await
            .map_err(|error| format!("connect failed: {error}"))?;
        let request = format!(
            "GET /metrics?model={} HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            encode_query_component(model)
        );
        stream
            .write_all(request.as_bytes())
            .await
            .map_err(|error| format!("send failed: {error}"))?;
        let mut raw: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match stream.read(&mut chunk).await {
                Ok(0) => break,
                Ok(count) => {
                    raw.extend_from_slice(&chunk[..count]);
                    if raw.len() > MAX_METRICS_BODY_BYTES {
                        return Err("response exceeded size limit".to_string());
                    }
                    // Do not depend on the server closing the
                    // connection. Stop as soon as the headers say the
                    // full body has arrived.
                    if response_complete(&raw) {
                        break;
                    }
                }
                Err(error) => return Err(format!("read failed: {error}")),
            }
        }
        Ok(raw)
    };
    let raw = tokio::time::timeout(Duration::from_secs(5), fetch)
        .await
        .map_err(|_| "timed out after 5 seconds".to_string())??;
    let text = String::from_utf8_lossy(&raw);
    let mut parts = text.splitn(2, "\r\n\r\n");
    let Some(head) = parts.next() else {
        return Err("response had no headers".to_string());
    };
    let status_line = head.lines().next().unwrap_or_default();
    let status = status_line.split_whitespace().nth(1).unwrap_or("?");
    if status != "200" {
        return Err(format!("HTTP status {status}"));
    }
    let body = parts.next().unwrap_or("");
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        Ok(String::from_utf8_lossy(&dechunk(body.as_bytes())).into_owned())
    } else {
        Ok(body.to_string())
    }
}

fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// True when the response headers promise a body length that has
/// fully arrived, or a chunked body has its terminating zero chunk.
/// Servers that ignore `Connection: close` keep the socket open, so
/// reading to EOF alone would waste the whole timeout on each scrape.
fn response_complete(raw: &[u8]) -> bool {
    let Some(header_end) = find_subslice(raw, b"\r\n\r\n") else {
        return false;
    };
    let head = String::from_utf8_lossy(&raw[..header_end]).to_ascii_lowercase();
    let body = &raw[header_end + 4..];
    if head.contains("transfer-encoding: chunked") {
        return body.ends_with(b"0\r\n\r\n");
    }
    for line in head.lines() {
        if let Some(value) = line.strip_prefix("content-length:")
            && let Ok(expected) = value.trim().parse::<usize>()
        {
            return body.len() >= expected;
        }
    }
    false
}

fn dechunk(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(end) = find_subslice(rest, b"\r\n") {
        let size_str = String::from_utf8_lossy(&rest[..end]);
        let size_str = size_str.split(';').next().unwrap_or("").trim();
        let Ok(size) = usize::from_str_radix(size_str, 16) else {
            break;
        };
        rest = &rest[end + 2..];
        if size == 0 {
            break;
        }
        let take = size.min(rest.len());
        out.extend_from_slice(&rest[..take]);
        rest = &rest[take..];
        if rest.starts_with(b"\r\n") {
            rest = &rest[2..];
        }
    }
    out
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

struct SystemSampler {
    system: System,
    disks: Disks,
    components: Components,
    networks: Networks,
    previous_disk_counters: Option<DiskCounters>,
    peak_process_rss: u64,
    gpu: GpuSampler,
}

impl SystemSampler {
    fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_usage();
        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            components: Components::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            previous_disk_counters: None,
            peak_process_rss: 0,
            gpu: GpuSampler::new(),
        }
    }

    fn reset_process_peak(&mut self) {
        self.peak_process_rss = 0;
    }

    /// Returns the system/process values followed by the GPU values.
    /// They land on opposite sides of the scrape-health columns in
    /// `SELECTED_METRICS`, so they travel as separate vectors.
    fn sample(
        &mut self,
        process_id: Option<u32>,
        model_alias: &str,
    ) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_disk_usage(),
        );
        self.disks.refresh(true);
        self.components.refresh(true);
        self.networks.refresh(true);

        let (disk_read_bytes, disk_written_bytes) =
            self.disks.iter().fold((0u64, 0u64), |totals, disk| {
                let usage = disk.usage();
                (
                    totals.0.saturating_add(usage.read_bytes),
                    totals.1.saturating_add(usage.written_bytes),
                )
            });
        let disk_total = self
            .disks
            .iter()
            .fold(0u64, |total, disk| total.saturating_add(disk.total_space()));
        let disk_available = self.disks.iter().fold(0u64, |total, disk| {
            total.saturating_add(disk.available_space())
        });
        let min_disk_available = self.disks.iter().map(|disk| disk.available_space()).min();
        let disk_io = self.disk_io_metrics();
        let process = self.process_metrics(process_id, model_alias);
        let tracked_pids = (!process.pids.is_empty()).then_some(&process.pids);
        let gpu_values = self.gpu.sample(tracked_pids).values();
        let load = system_load_average();
        let cpu_usage_max = self
            .system
            .cpus()
            .iter()
            .map(|cpu| cpu.cpu_usage())
            .reduce(f32::max);
        let cpu_frequencies = self
            .system
            .cpus()
            .iter()
            .map(|cpu| cpu.frequency())
            .collect::<Vec<_>>();
        let cpu_frequency_max = cpu_frequencies
            .iter()
            .copied()
            .filter(|value| *value > 0)
            .max();
        let cpu_frequency_min = cpu_frequencies
            .iter()
            .copied()
            .filter(|value| *value > 0)
            .min();
        let temperature_max = self
            .components
            .iter()
            .filter(|component| {
                let label = component.label().to_ascii_lowercase();
                label.contains("cpu")
                    || label.contains("core")
                    || label.contains("package")
                    || label.starts_with("tctl")
                    || label.starts_with("tccd")
            })
            .filter_map(|component| component.temperature())
            .reduce(f32::max);
        let network_totals = self
            .networks
            .iter()
            .fold([0u64; 4], |mut totals, (_, data)| {
                totals[0] = totals[0].saturating_add(data.received());
                totals[1] = totals[1].saturating_add(data.transmitted());
                totals[2] = totals[2].saturating_add(data.errors_on_received());
                totals[3] = totals[3].saturating_add(data.errors_on_transmitted());
                totals
            });
        let network_packets = self
            .networks
            .iter()
            .fold([0u64; 2], |mut totals, (_, data)| {
                totals[0] = totals[0].saturating_add(data.packets_received());
                totals[1] = totals[1].saturating_add(data.packets_transmitted());
                totals
            });
        let host_counters = read_host_counters();

        (
            vec![
                Some(f64::from(self.system.global_cpu_usage())),
                Some(self.system.used_memory() as f64),
                Some(self.system.total_memory() as f64),
                Some(disk_read_bytes as f64),
                Some(disk_written_bytes as f64),
                Some(self.system.used_swap() as f64),
                Some(self.system.total_swap() as f64),
                Some(self.system.available_memory() as f64),
                load[0],
                load[1],
                load[2],
                Some(self.system.cpus().len() as f64),
                cpu_usage_max.map(f64::from),
                cpu_frequency_max.map(|value| value as f64),
                cpu_frequency_min.map(|value| value as f64),
                temperature_max.map(f64::from),
                Some(disk_total as f64),
                Some(disk_available as f64),
                min_disk_available.map(|value| value as f64),
                disk_io[0],
                disk_io[1],
                disk_io[2],
                disk_io[3],
                host_counters.swap_in_pages.map(|value| value as f64),
                host_counters.swap_out_pages.map(|value| value as f64),
                host_counters.major_page_faults.map(|value| value as f64),
                host_counters.oom_kills.map(|value| value as f64),
                process.cgroup_oom_kills,
                host_counters.memory_pressure,
                host_counters.io_pressure,
                host_counters.cpu_pressure,
                Some(network_totals[0] as f64),
                Some(network_totals[1] as f64),
                Some(network_packets[0] as f64),
                Some(network_packets[1] as f64),
                Some(network_totals[2] as f64),
                Some(network_totals[3] as f64),
                process.cpu_usage,
                process.rss_bytes,
                process.virtual_memory_bytes,
                process.disk_read_bytes,
                process.disk_written_bytes,
                process.uptime_seconds,
                process.thread_count,
                process.open_file_count,
                process.process_count,
                process.peak_rss_bytes,
                process.page_faults,
                process.major_page_faults,
            ],
            gpu_values,
        )
    }

    fn disk_io_metrics(&mut self) -> [Option<f64>; 4] {
        let Some(current) = read_linux_disk_counters() else {
            return [None; 4];
        };
        let previous = self.previous_disk_counters.replace(current);
        let latencies = previous.map(|previous| {
            let read_ops = current.read_ops.saturating_sub(previous.read_ops);
            let write_ops = current.write_ops.saturating_sub(previous.write_ops);
            let read_ms = current.read_ms.saturating_sub(previous.read_ms);
            let write_ms = current.write_ms.saturating_sub(previous.write_ms);
            [(read_ops, read_ms), (write_ops, write_ms)].map(|(ops, milliseconds)| {
                Some(if ops == 0 {
                    0.0
                } else {
                    milliseconds as f64 / ops as f64
                })
            })
        });
        [
            latencies.and_then(|values| values[0]),
            latencies.and_then(|values| values[1]),
            Some(current.in_progress as f64),
            Some(current.io_ms as f64),
        ]
    }

    fn process_metrics(&mut self, process_id: Option<u32>, model_alias: &str) -> ProcessMetrics {
        let Some(root) = process_id.map(Pid::from_u32) else {
            return ProcessMetrics::default();
        };
        let processes = self.system.processes();
        if !processes.contains_key(&root) {
            return ProcessMetrics::default();
        }
        let mut family = std::collections::HashSet::from([root]);
        family.extend(processes.iter().filter_map(|(pid, process)| {
            let name = process.name().to_string_lossy();
            let command = process
                .cmd()
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            is_model_server(&name, &command, model_alias).then_some(*pid)
        }));
        loop {
            let new_children: Vec<_> = processes
                .iter()
                .filter(|(pid, process)| {
                    !family.contains(pid)
                        && process
                            .parent()
                            .is_some_and(|parent| family.contains(&parent))
                })
                .map(|(pid, _)| *pid)
                .collect();
            if new_children.is_empty() {
                break;
            }
            family.extend(new_children);
        }
        let mut result = ProcessMetrics {
            process_count: Some(family.len() as f64),
            uptime_seconds: processes
                .get(&root)
                .map(|process| process.run_time() as f64),
            ..ProcessMetrics::default()
        };
        let mut rss = 0u64;
        let mut virtual_memory = 0u64;
        let mut cpu_usage = 0.0f64;
        let mut disk_read_bytes = 0u64;
        let mut disk_written_bytes = 0u64;
        let mut root_found = false;
        for pid in &family {
            let Some(process) = processes.get(pid) else {
                continue;
            };
            root_found |= *pid == root;
            rss = rss.saturating_add(process.memory());
            virtual_memory = virtual_memory.saturating_add(process.virtual_memory());
            cpu_usage += f64::from(process.cpu_usage());
            let usage = process.disk_usage();
            disk_read_bytes = disk_read_bytes.saturating_add(usage.read_bytes);
            disk_written_bytes = disk_written_bytes.saturating_add(usage.written_bytes);
        }
        if root_found {
            result.pids = family.iter().map(|pid| pid.as_u32()).collect();
            self.peak_process_rss = self.peak_process_rss.max(rss);
            result.cpu_usage = Some(cpu_usage);
            result.rss_bytes = Some(rss as f64);
            result.virtual_memory_bytes = Some(virtual_memory as f64);
            result.disk_read_bytes = Some(disk_read_bytes as f64);
            result.disk_written_bytes = Some(disk_written_bytes as f64);
            result.peak_rss_bytes = Some(self.peak_process_rss as f64);
            let counters = read_linux_process_counters(&family);
            result.thread_count = counters.thread_count;
            result.open_file_count = counters.open_file_count;
            result.page_faults = counters.page_faults;
            result.major_page_faults = counters.major_page_faults;
            result.cgroup_oom_kills = counters.cgroup_oom_kills;
        }
        result
    }
}

fn is_model_server(name: &str, command: &[String], model_alias: &str) -> bool {
    if model_alias.trim().is_empty() || !is_model_server_executable(name, command) {
        return false;
    }

    command.iter().enumerate().any(|(index, argument)| {
        let aliases = if argument == "--alias" {
            command.get(index + 1).map(String::as_str)
        } else {
            argument.strip_prefix("--alias=")
        };
        aliases.is_some_and(|aliases| {
            aliases
                .split(',')
                .any(|alias| alias.trim() == model_alias.trim())
        })
    })
}

fn is_model_server_executable(name: &str, command: &[String]) -> bool {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = name
        .rsplit_once('.')
        .filter(|(_, extension)| extension.eq_ignore_ascii_case("exe"))
        .map_or(name, |(stem, _)| stem);
    if stem.eq_ignore_ascii_case("llama-server") {
        return true;
    }
    if !stem.eq_ignore_ascii_case("llama") {
        return false;
    }
    command
        .iter()
        .skip(1)
        .any(|argument| argument.eq_ignore_ascii_case("serve"))
}

#[derive(Default)]
struct ProcessMetrics {
    pids: std::collections::HashSet<u32>,
    cpu_usage: Option<f64>,
    rss_bytes: Option<f64>,
    virtual_memory_bytes: Option<f64>,
    disk_read_bytes: Option<f64>,
    disk_written_bytes: Option<f64>,
    uptime_seconds: Option<f64>,
    thread_count: Option<f64>,
    open_file_count: Option<f64>,
    process_count: Option<f64>,
    peak_rss_bytes: Option<f64>,
    page_faults: Option<f64>,
    major_page_faults: Option<f64>,
    cgroup_oom_kills: Option<f64>,
}

#[derive(Clone, Copy, Default)]
struct DiskCounters {
    read_ops: u64,
    read_ms: u64,
    write_ops: u64,
    write_ms: u64,
    in_progress: u64,
    io_ms: u64,
}

#[derive(Default)]
struct HostCounters {
    swap_in_pages: Option<u64>,
    swap_out_pages: Option<u64>,
    major_page_faults: Option<u64>,
    oom_kills: Option<u64>,
    memory_pressure: Option<f64>,
    io_pressure: Option<f64>,
    cpu_pressure: Option<f64>,
}

fn system_load_average() -> [Option<f64>; 3] {
    #[cfg(target_os = "windows")]
    {
        [None; 3]
    }
    #[cfg(not(target_os = "windows"))]
    {
        let load = System::load_average();
        [Some(load.one), Some(load.five), Some(load.fifteen)]
    }
}

fn read_host_counters() -> HostCounters {
    #[cfg(target_os = "linux")]
    {
        let vmstat = std::fs::read_to_string("/proc/vmstat").ok();
        HostCounters {
            swap_in_pages: proc_counter(vmstat.as_deref(), "pswpin"),
            swap_out_pages: proc_counter(vmstat.as_deref(), "pswpout"),
            major_page_faults: proc_counter(vmstat.as_deref(), "pgmajfault"),
            oom_kills: proc_counter(vmstat.as_deref(), "oom_kill"),
            memory_pressure: read_pressure_avg10("/proc/pressure/memory"),
            io_pressure: read_pressure_avg10("/proc/pressure/io"),
            cpu_pressure: read_pressure_avg10("/proc/pressure/cpu"),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        HostCounters::default()
    }
}

#[cfg(any(target_os = "linux", test))]
fn proc_counter(contents: Option<&str>, key: &str) -> Option<u64> {
    contents?.lines().find_map(|line| {
        let (name, value) = line.split_once(' ')?;
        (name == key).then(|| value.parse().ok()).flatten()
    })
}

#[cfg(target_os = "linux")]
fn read_pressure_avg10(path: &str) -> Option<f64> {
    let contents = std::fs::read_to_string(path).ok()?;
    let line = contents.lines().find(|line| line.starts_with("some "))?;
    line.split_whitespace().find_map(|field| {
        let (key, value) = field.split_once('=')?;
        (key == "avg10")
            .then(|| value.parse::<f64>().ok())
            .flatten()
    })
}

fn read_linux_disk_counters() -> Option<DiskCounters> {
    #[cfg(target_os = "linux")]
    {
        let contents = std::fs::read_to_string("/proc/diskstats").ok()?;
        let mut totals = DiskCounters::default();
        let mut found = false;
        for line in contents.lines() {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() < 14 {
                continue;
            }
            let name = fields[2];
            if name.starts_with("loop")
                || name.starts_with("ram")
                || !Path::new("/sys/block").join(name).exists()
            {
                continue;
            }
            let values: Option<Vec<u64>> = fields[3..14]
                .iter()
                .map(|value| value.parse().ok())
                .collect();
            let Some(values) = values else {
                continue;
            };
            found = true;
            totals.read_ops = totals.read_ops.saturating_add(values[0]);
            totals.read_ms = totals.read_ms.saturating_add(values[3]);
            totals.write_ops = totals.write_ops.saturating_add(values[4]);
            totals.write_ms = totals.write_ms.saturating_add(values[7]);
            totals.in_progress = totals.in_progress.saturating_add(values[8]);
            totals.io_ms = totals.io_ms.saturating_add(values[9]);
        }
        found.then_some(totals)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[derive(Default)]
struct LinuxProcessCounters {
    thread_count: Option<f64>,
    open_file_count: Option<f64>,
    page_faults: Option<f64>,
    major_page_faults: Option<f64>,
    cgroup_oom_kills: Option<f64>,
}

fn read_linux_process_counters(pids: &std::collections::HashSet<Pid>) -> LinuxProcessCounters {
    #[cfg(target_os = "linux")]
    {
        let mut counters = LinuxProcessCounters::default();
        let mut thread_total = 0u64;
        let mut thread_processes = 0;
        let mut file_total = 0u64;
        let mut file_processes = 0;
        let mut page_fault_total = 0u64;
        let mut major_fault_total = 0u64;
        let mut stat_processes = 0;
        let mut cgroups = std::collections::HashSet::new();
        let mut cgroup_oom_total = 0u64;
        let mut cgroup_event_files = 0;
        for pid in pids {
            let proc_dir = Path::new("/proc").join(pid.as_u32().to_string());
            if let Ok(status) = std::fs::read_to_string(proc_dir.join("status"))
                && let Some(threads) = proc_status_counter(&status, "Threads")
            {
                thread_total = thread_total.saturating_add(threads);
                thread_processes += 1;
            }
            if let Ok(entries) = std::fs::read_dir(proc_dir.join("fd")) {
                file_total = file_total.saturating_add(entries.count() as u64);
                file_processes += 1;
            }
            if let Ok(stat) = std::fs::read_to_string(proc_dir.join("stat"))
                && let Some((minor, major)) = process_faults(&stat)
            {
                page_fault_total = page_fault_total.saturating_add(minor + major);
                major_fault_total = major_fault_total.saturating_add(major);
                stat_processes += 1;
            }
            if let Ok(cgroup_file) = std::fs::read_to_string(proc_dir.join("cgroup"))
                && let Some(path) = cgroup_file
                    .lines()
                    .find_map(|line| line.strip_prefix("0::"))
                    .map(|path| Path::new("/sys/fs/cgroup").join(path.trim_start_matches('/')))
                && cgroups.insert(path.clone())
                && let Ok(events) = std::fs::read_to_string(path.join("memory.events.local"))
                && let Some(oom_kills) = proc_counter(Some(&events), "oom_kill")
            {
                cgroup_oom_total = cgroup_oom_total.saturating_add(oom_kills);
                cgroup_event_files += 1;
            }
        }
        counters.thread_count = (thread_processes > 0).then_some(thread_total as f64);
        counters.open_file_count = (file_processes > 0).then_some(file_total as f64);
        counters.page_faults = (stat_processes > 0).then_some(page_fault_total as f64);
        counters.major_page_faults = (stat_processes > 0).then_some(major_fault_total as f64);
        counters.cgroup_oom_kills = (cgroup_event_files > 0).then_some(cgroup_oom_total as f64);
        counters
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pids;
        LinuxProcessCounters::default()
    }
}

#[cfg(any(target_os = "linux", test))]
fn proc_status_counter(contents: &str, key: &str) -> Option<u64> {
    contents.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name == key).then(|| value.trim().parse().ok()).flatten()
    })
}

#[cfg(any(target_os = "linux", test))]
fn process_faults(stat: &str) -> Option<(u64, u64)> {
    let fields = stat
        .get(stat.rfind(')')? + 1..)?
        .split_whitespace()
        .collect::<Vec<_>>();
    Some((fields.get(7)?.parse().ok()?, fields.get(9)?.parse().ok()?))
}

/// Spawns the background collector. While a run is starting or running it
/// scrapes the llama.cpp `/metrics` endpoint and appends one sample per
/// scrape to the daily binary log in `log_dir`.
pub fn spawn_collector(
    pool: SqlitePool,
    runtime: RuntimeManager,
    llama_host: String,
    llama_port: u16,
    interval: Duration,
    log_dir: PathBuf,
) {
    tokio::spawn(async move {
        let mut writer = DailyBinaryWriter::new(log_dir);
        prune_old_logs(writer.dir(), &date_string_ms(now_unix_ms()));
        let mut preset_names: HashMap<String, String> = HashMap::new();
        let mut next_attempt = Instant::now();
        let mut active_run: Option<String> = None;
        let mut system_sampler = SystemSampler::new();
        let mut scrape_successes = 0u64;
        let mut scrape_failures = 0u64;

        loop {
            tokio::time::sleep(POLL_INTERVAL).await;
            let status = runtime.get_status().await;
            let Some(run_id) = status.active_run_id.clone() else {
                active_run = None;
                continue;
            };
            if !matches!(status.state, ProcessState::Starting | ProcessState::Running) {
                continue;
            }
            if status.state == ProcessState::Starting {
                continue;
            }
            if active_run.as_deref() != Some(run_id.as_str()) {
                active_run = Some(run_id.clone());
                next_attempt = Instant::now();
                system_sampler.reset_process_peak();
                scrape_successes = 0;
                scrape_failures = 0;
            }
            if Instant::now() < next_attempt {
                continue;
            }

            let preset_id = status.active_preset_id.clone().unwrap_or_default();
            let preset_name = match preset_names.get(&run_id) {
                Some(name) => name.clone(),
                None => {
                    let name = match presets::get(&pool, &preset_id).await {
                        Ok(Some(preset)) => preset.name,
                        _ => preset_id.clone(),
                    };
                    preset_names.insert(run_id.clone(), name.clone());
                    name
                }
            };

            // The llama.cpp router proxies /metrics to the model named
            // by the query parameter. This keeps scraping on the stable
            // service address instead of the model's dynamic child port.
            let scrape_started = Instant::now();
            match fetch_metrics(&llama_host, llama_port, &preset_name).await {
                Ok(body) => {
                    scrape_successes = scrape_successes.saturating_add(1);
                    let values = sample_values(
                        Some(&body),
                        system_sampler.sample(status.process_id, &preset_name),
                        &status,
                        true,
                        scrape_started.elapsed(),
                        scrape_successes,
                        scrape_failures,
                    );
                    let sample = BinarySample {
                        timestamp_ms: now_unix_ms(),
                        run_id: run_id.clone(),
                        preset_name,
                        values,
                    };
                    if let Err(error) = writer.append(&sample).await {
                        eprintln!("failed to write metrics sample: {error}");
                    }
                    next_attempt = Instant::now() + interval;
                }
                Err(reason) => {
                    scrape_failures = scrape_failures.saturating_add(1);
                    eprintln!(
                        "metrics scrape of {llama_host}:{llama_port} for model {preset_name:?} failed ({reason}); will retry"
                    );
                    let values = sample_values(
                        None,
                        system_sampler.sample(status.process_id, &preset_name),
                        &status,
                        false,
                        scrape_started.elapsed(),
                        scrape_successes,
                        scrape_failures,
                    );
                    let sample = BinarySample {
                        timestamp_ms: now_unix_ms(),
                        run_id: run_id.clone(),
                        preset_name,
                        values,
                    };
                    if let Err(error) = writer.append(&sample).await {
                        eprintln!("failed to write metrics sample: {error}");
                    }
                    next_attempt = Instant::now() + FAILED_SCRAPE_RETRY.min(interval);
                }
            }
        }
    });
}

fn sample_values(
    metrics_body: Option<&str>,
    sampled: (Vec<Option<f64>>, Vec<Option<f64>>),
    status: &crate::runtime::RuntimeStatus,
    scrape_success: bool,
    scrape_duration: Duration,
    scrape_successes: u64,
    scrape_failures: u64,
) -> Vec<Option<f64>> {
    let mut values = metrics_body
        .map(parse_metrics)
        .unwrap_or_else(|| vec![None; SELECTED_METRICS.len()]);
    let (mut system_values, mut gpu_values) = sampled;
    values.truncate(LEGACY_METRICS.len());
    values.append(&mut system_values);
    values.extend([
        Some(f64::from(status.restart_count)),
        status.last_exit_code.map(f64::from),
        Some(f64::from(scrape_success)),
        Some(scrape_duration.as_secs_f64() * 1000.0),
        Some(scrape_successes as f64),
        Some(scrape_failures as f64),
    ]);
    values.append(&mut gpu_values);
    debug_assert_eq!(values.len(), SELECTED_METRICS.len());
    values
}

// Binary log primitives.

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn encode_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7F) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn encode_zigzag(out: &mut Vec<u8>, value: i64) {
    let zigzag = ((value << 1) ^ (value >> 63)) as u64;
    encode_varint(out, zigzag);
}

/// Stores a value as the trimmed XOR against the previous value.
/// `0xFF` means unchanged. Any other marker byte packs the leading and
/// trailing zero byte counts of the XOR into its two nibbles, followed
/// by the meaningful middle bytes.
fn encode_xor_value(out: &mut Vec<u8>, previous: f64, value: f64) {
    let xor = previous.to_bits() ^ value.to_bits();
    if xor == 0 {
        out.push(0xFF);
        return;
    }
    let bytes = xor.to_le_bytes();
    let low_zeros = bytes.iter().take_while(|byte| **byte == 0).count();
    let high_zeros = bytes.iter().rev().take_while(|byte| **byte == 0).count();
    out.push(((low_zeros as u8) << 4) | (high_zeros as u8));
    out.extend_from_slice(&bytes[low_zeros..8 - high_zeros]);
}

struct SliceReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> SliceReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn is_done(&self) -> bool {
        self.pos == self.bytes.len()
    }

    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.pos)?;
        self.pos += 1;
        Some(byte)
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(count)?;
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn u16_le(&mut self) -> Option<u16> {
        let bytes = self.take(2)?;
        Some(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn u32_le(&mut self) -> Option<u32> {
        let bytes = self.take(4)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value: u64 = 0;
        let mut shift = 0u32;
        loop {
            let byte = self.byte()?;
            value |= u64::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
            shift += 7;
            if shift >= 64 {
                return None;
            }
        }
    }

    fn zigzag(&mut self) -> Option<i64> {
        let raw = self.varint()?;
        Some(((raw >> 1) as i64) ^ -((raw & 1) as i64))
    }

    fn xor_value(&mut self, previous: f64) -> Option<f64> {
        let marker = self.byte()?;
        if marker == 0xFF {
            return Some(previous);
        }
        let low_zeros = usize::from(marker >> 4);
        let high_zeros = usize::from(marker & 0x0F);
        if low_zeros > 7 || high_zeros > 7 || low_zeros + high_zeros >= 8 {
            return None;
        }
        let meaningful = self.take(8 - low_zeros - high_zeros)?;
        let mut bytes = [0u8; 8];
        bytes[low_zeros..low_zeros + meaningful.len()].copy_from_slice(meaningful);
        let xor = u64::from_le_bytes(bytes);
        Some(f64::from_bits(previous.to_bits() ^ xor))
    }
}

fn encode_header() -> Vec<u8> {
    let mut out = Vec::from(LOG_MAGIC.as_slice());
    out.extend_from_slice(&(SELECTED_METRICS.len() as u32).to_le_bytes());
    for name in SELECTED_METRICS {
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
    }
    out
}

/// Returns the header length and metric count for current or legacy logs.
fn parse_header(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut reader = SliceReader::new(bytes);
    let magic = reader.take(LOG_MAGIC.len())?;
    let is_current = magic == LOG_MAGIC.as_slice();
    let metric_count = reader.u32_le()? as usize;
    let expected_metrics = if is_current {
        SELECTED_METRICS
    } else if magic == PREVIOUS_LOG_MAGIC.as_slice() {
        PREVIOUS_METRICS
    } else if magic == OLDER_LOG_MAGIC.as_slice() {
        OLDER_METRICS
    } else if magic == LEGACY_LOG_MAGIC.as_slice() {
        LEGACY_METRICS
    } else {
        return None;
    };
    if metric_count != expected_metrics.len() {
        return None;
    }
    for expected in expected_metrics {
        let len = usize::from(reader.u16_le()?);
        if reader.take(len)? != expected.as_bytes() {
            return None;
        }
    }
    Some((reader.pos, metric_count))
}

fn frame_record(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc32(payload).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn run_uuid_bytes(run_id: &str) -> [u8; 16] {
    uuid::Uuid::parse_str(run_id).map_or([0u8; 16], |uuid| *uuid.as_bytes())
}

#[derive(Clone, Debug)]
struct IdxEntry {
    timestamp_ms: i64,
    offset: u64,
    sample_count: u64,
    prev_values: Vec<f64>,
}

impl IdxEntry {
    fn initial(offset: u64, metric_count: usize) -> Self {
        Self {
            timestamp_ms: 0,
            offset,
            sample_count: 0,
            prev_values: vec![0.0; metric_count],
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(IDX_ENTRY_SIZE);
        out.extend_from_slice(&self.timestamp_ms.to_le_bytes());
        out.extend_from_slice(&self.offset.to_le_bytes());
        out.extend_from_slice(&self.sample_count.to_le_bytes());
        for value in &self.prev_values {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    fn decode(bytes: &[u8], metric_count: usize) -> Vec<Self> {
        let entry_size = 24 + metric_count * 8;
        bytes
            .chunks_exact(entry_size)
            .filter_map(|chunk| {
                let mut reader = SliceReader::new(chunk);
                let timestamp_ms = i64::from_le_bytes(reader.take(8)?.try_into().ok()?);
                let offset = u64::from_le_bytes(reader.take(8)?.try_into().ok()?);
                let sample_count = u64::from_le_bytes(reader.take(8)?.try_into().ok()?);
                let mut prev_values = Vec::with_capacity(metric_count);
                for _ in 0..metric_count {
                    prev_values.push(f64::from_le_bytes(reader.take(8)?.try_into().ok()?));
                }
                Some(Self {
                    timestamp_ms,
                    offset,
                    sample_count,
                    prev_values,
                })
            })
            .collect()
    }
}

fn encode_run_entry(slot: u32, uuid_bytes: &[u8; 16], preset_name: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 16 + 2 + preset_name.len());
    out.extend_from_slice(&slot.to_le_bytes());
    out.extend_from_slice(uuid_bytes);
    out.extend_from_slice(&(preset_name.len() as u16).to_le_bytes());
    out.extend_from_slice(preset_name.as_bytes());
    out
}

fn parse_run_entries(bytes: &[u8]) -> HashMap<u32, (String, String)> {
    let mut reader = SliceReader::new(bytes);
    let mut runs = HashMap::new();
    while reader.remaining() > 0 {
        let Some(slot) = reader.u32_le() else { break };
        let Some(uuid_bytes) = reader.take(16) else {
            break;
        };
        let Some(name_len) = reader.u16_le() else {
            break;
        };
        let Some(name_bytes) = reader.take(usize::from(name_len)) else {
            break;
        };
        let run_id = uuid::Uuid::from_slice(uuid_bytes)
            .map_or_else(|_| String::new(), |uuid| uuid.to_string());
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        runs.insert(slot, (run_id, name));
    }
    runs
}

#[derive(Clone, Debug)]
struct RawSample {
    timestamp_ms: i64,
    slot: u32,
    values: Vec<Option<f64>>,
}

#[derive(Clone, Debug)]
struct DecodeState {
    slots: HashMap<u32, (String, String)>,
    prev_values: Vec<f64>,
    prev_ts: i64,
    sample_count: u64,
    since_checkpoint: usize,
}

impl DecodeState {
    fn new(metric_count: usize) -> Self {
        Self {
            slots: HashMap::new(),
            prev_values: vec![0.0; metric_count],
            prev_ts: 0,
            sample_count: 0,
            since_checkpoint: 0,
        }
    }
}

struct DecodeOutcome {
    samples: Vec<RawSample>,
    checkpoints: Vec<IdxEntry>,
    valid_len: usize,
}

/// Decodes framed records from `bytes`, which starts right after the
/// file header at absolute file offset `base_offset`. Decoding stops at
/// the first record with a bad length, CRC, or payload. State carries
/// the decoder position so a segment can start from a checkpoint.
fn decode_records(
    bytes: &[u8],
    base_offset: u64,
    state: &mut DecodeState,
    metric_count: usize,
    collect_samples: bool,
) -> DecodeOutcome {
    let mut samples = Vec::new();
    let mut checkpoints = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= bytes.len() {
        let record_start = pos;
        let mut header = SliceReader::new(&bytes[pos..]);
        let Some(payload_len) = header.u32_le().map(|value| value as usize) else {
            break;
        };
        let Some(stored_crc) = header.u32_le() else {
            break;
        };
        if payload_len == 0 || payload_len > bytes.len() - record_start - 8 {
            break;
        }
        let payload = &bytes[record_start + 8..record_start + 8 + payload_len];
        if crc32(payload) != stored_crc {
            break;
        }
        let mut reader = SliceReader::new(payload);
        let Some(record_type) = reader.byte() else {
            break;
        };
        match record_type {
            RECORD_RUN_START => {
                let Some(slot) = reader.varint() else { break };
                let Ok(slot) = u32::try_from(slot) else {
                    break;
                };
                let Some(uuid_bytes) = reader.take(16) else {
                    break;
                };
                let Some(name_len) = reader.u16_le() else {
                    break;
                };
                let Some(name_bytes) = reader.take(usize::from(name_len)) else {
                    break;
                };
                if !reader.is_done() {
                    break;
                }
                let run_id = uuid::Uuid::from_slice(uuid_bytes)
                    .map_or_else(|_| String::new(), |uuid| uuid.to_string());
                let name = String::from_utf8_lossy(name_bytes).into_owned();
                state.slots.insert(slot, (run_id, name));
                state.prev_values = vec![0.0; metric_count];
                state.since_checkpoint = 0;
                checkpoints.push(IdxEntry {
                    timestamp_ms: state.prev_ts,
                    offset: base_offset + record_start as u64,
                    sample_count: state.sample_count,
                    prev_values: state.prev_values.clone(),
                });
            }
            RECORD_SAMPLE => {
                let Some(ts_delta) = reader.zigzag() else {
                    break;
                };
                let Some(slot) = reader.varint() else { break };
                let Ok(slot) = u32::try_from(slot) else {
                    break;
                };
                let mask_len = metric_count.div_ceil(8);
                let Some(validity_bytes) = reader.take(mask_len) else {
                    break;
                };
                let mut next_prev = state.prev_values.clone();
                let mut values = Vec::with_capacity(metric_count);
                let mut ok = true;
                for (index, slot_value) in next_prev.iter_mut().enumerate() {
                    if validity_bytes[index / 8] & (1 << (index % 8)) != 0 {
                        match reader.xor_value(*slot_value) {
                            Some(value) => {
                                *slot_value = value;
                                values.push(Some(value));
                            }
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    } else {
                        values.push(None);
                    }
                }
                if !ok || !reader.is_done() {
                    break;
                }
                let timestamp_ms = state.prev_ts + ts_delta;
                state.prev_values = next_prev;
                state.prev_ts = timestamp_ms;
                state.sample_count += 1;
                state.since_checkpoint += 1;
                pos = record_start + 8 + payload_len;
                if collect_samples {
                    samples.push(RawSample {
                        timestamp_ms,
                        slot,
                        values,
                    });
                }
                if state.since_checkpoint >= CHECKPOINT_INTERVAL_SAMPLES {
                    state.since_checkpoint = 0;
                    checkpoints.push(IdxEntry {
                        timestamp_ms,
                        offset: base_offset + pos as u64,
                        sample_count: state.sample_count,
                        prev_values: state.prev_values.clone(),
                    });
                }
                continue;
            }
            _ => break,
        }
        pos = record_start + 8 + payload_len;
    }
    DecodeOutcome {
        samples,
        checkpoints,
        valid_len: pos,
    }
}

// Daily writer.

struct DailyBinaryWriter {
    dir: PathBuf,
    date: Option<String>,
    log_file: Option<tokio::fs::File>,
    idx_file: Option<tokio::fs::File>,
    runs_file: Option<tokio::fs::File>,
    offset: u64,
    slots: HashMap<String, u32>,
    next_slot: u32,
    prev_values: Vec<f64>,
    prev_ts: i64,
    sample_count: u64,
    since_checkpoint: usize,
}

impl DailyBinaryWriter {
    fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            date: None,
            log_file: None,
            idx_file: None,
            runs_file: None,
            offset: 0,
            slots: HashMap::new(),
            next_slot: 0,
            prev_values: vec![0.0; SELECTED_METRICS.len()],
            prev_ts: 0,
            sample_count: 0,
            since_checkpoint: 0,
        }
    }

    fn dir(&self) -> &Path {
        &self.dir
    }

    async fn append(&mut self, sample: &BinarySample) -> io::Result<()> {
        let today = date_string_ms(sample.timestamp_ms);
        if self.date.as_deref() != Some(today.as_str()) {
            self.open_day(&today).await?;
        }
        let slot = match self.slots.get(&sample.run_id) {
            Some(slot) => *slot,
            None => {
                let slot = self.next_slot;
                self.append_run_start(slot, sample).await?;
                slot
            }
        };

        let mut payload = vec![RECORD_SAMPLE];
        encode_zigzag(&mut payload, sample.timestamp_ms - self.prev_ts);
        encode_varint(&mut payload, u64::from(slot));
        let mut validity = vec![0u8; sample.values.len().div_ceil(8)];
        for (index, value) in sample.values.iter().enumerate() {
            if value.is_some() {
                validity[index / 8] |= 1 << (index % 8);
            }
        }
        payload.extend_from_slice(&validity);
        for (index, value) in sample.values.iter().enumerate() {
            if let Some(value) = value {
                encode_xor_value(&mut payload, self.prev_values[index], *value);
                self.prev_values[index] = *value;
            }
        }
        let record = frame_record(&payload);
        self.write_log(&record).await?;
        self.prev_ts = sample.timestamp_ms;
        self.sample_count += 1;
        self.since_checkpoint += 1;
        if self.since_checkpoint >= CHECKPOINT_INTERVAL_SAMPLES {
            self.since_checkpoint = 0;
            self.write_checkpoint(self.offset).await?;
        }
        Ok(())
    }

    async fn append_run_start(&mut self, slot: u32, sample: &BinarySample) -> io::Result<()> {
        let uuid_bytes = run_uuid_bytes(&sample.run_id);
        let mut payload = vec![RECORD_RUN_START];
        encode_varint(&mut payload, u64::from(slot));
        payload.extend_from_slice(&uuid_bytes);
        payload.extend_from_slice(&(sample.preset_name.len() as u16).to_le_bytes());
        payload.extend_from_slice(sample.preset_name.as_bytes());
        let record_start = self.offset;
        self.write_log(&frame_record(&payload)).await?;
        if let Some(runs_file) = self.runs_file.as_mut() {
            runs_file
                .write_all(&encode_run_entry(slot, &uuid_bytes, &sample.preset_name))
                .await?;
            runs_file.flush().await?;
        }
        self.slots.insert(sample.run_id.clone(), slot);
        self.next_slot = slot + 1;
        self.prev_values = vec![0.0; SELECTED_METRICS.len()];
        self.since_checkpoint = 0;
        self.write_checkpoint(record_start).await?;
        Ok(())
    }

    async fn write_log(&mut self, record: &[u8]) -> io::Result<()> {
        if let Some(file) = self.log_file.as_mut() {
            file.write_all(record).await?;
            // tokio fs files buffer writes. Flush so readers using other
            // handles see the sample now, not at some later buffer drain.
            file.flush().await?;
        }
        self.offset += record.len() as u64;
        Ok(())
    }

    async fn write_checkpoint(&mut self, offset: u64) -> io::Result<()> {
        let entry = IdxEntry {
            timestamp_ms: self.prev_ts,
            offset,
            sample_count: self.sample_count,
            prev_values: self.prev_values.clone(),
        };
        if let Some(file) = self.idx_file.as_mut() {
            file.write_all(&entry.encode()).await?;
            file.flush().await?;
        }
        Ok(())
    }

    /// Opens the day files for appends. An existing `.mlog` is scanned
    /// to rebuild slot state and decoder position, a torn tail record
    /// is truncated, and the `.idx` and `.runs` files are regenerated
    /// from the valid prefix so all three files agree.
    async fn open_day(&mut self, today: &str) -> io::Result<()> {
        prune_old_logs(&self.dir, today);
        tokio::fs::create_dir_all(&self.dir).await?;
        let log_path = self.dir.join(metrics_filename(today));
        let idx_path = self.dir.join(metrics_idx_filename(today));
        let runs_path = self.dir.join(metrics_runs_filename(today));

        let mut existing = tokio::fs::read(&log_path).await.unwrap_or_default();
        if !existing.is_empty() {
            let Some((_, metric_count)) = parse_header(&existing) else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid metrics log header in {}", log_path.display()),
                ));
            };
            if metric_count != SELECTED_METRICS.len() {
                existing = migrate_old_log(&existing)?;
                tokio::fs::write(&log_path, &existing).await?;
            }
        }
        let (state, checkpoints, end_offset) = if existing.is_empty() {
            let header = encode_header();
            tokio::fs::write(&log_path, &header).await?;
            (
                DecodeState::new(SELECTED_METRICS.len()),
                vec![IdxEntry::initial(
                    header.len() as u64,
                    SELECTED_METRICS.len(),
                )],
                header.len() as u64,
            )
        } else {
            let Some((header_len, metric_count)) = parse_header(&existing) else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid metrics log header in {}", log_path.display()),
                ));
            };
            let mut scan_state = DecodeState::new(metric_count);
            let outcome = decode_records(
                &existing[header_len..],
                header_len as u64,
                &mut scan_state,
                metric_count,
                false,
            );
            let valid_abs = header_len + outcome.valid_len;
            if valid_abs < existing.len() {
                let file = tokio::fs::OpenOptions::new()
                    .write(true)
                    .open(&log_path)
                    .await?;
                file.set_len(valid_abs as u64).await?;
            }
            let mut entries = vec![IdxEntry::initial(header_len as u64, metric_count)];
            for entry in outcome.checkpoints {
                if entries.last().is_none_or(|last| {
                    last.offset != entry.offset || last.sample_count != entry.sample_count
                }) {
                    entries.push(entry);
                }
            }
            (scan_state, entries, valid_abs as u64)
        };

        let mut idx_bytes = Vec::new();
        for entry in &checkpoints {
            idx_bytes.extend_from_slice(&entry.encode());
        }
        tokio::fs::write(&idx_path, &idx_bytes).await?;

        let mut run_slots: Vec<(u32, (String, String))> = state
            .slots
            .iter()
            .map(|(slot, info)| (*slot, info.clone()))
            .collect();
        run_slots.sort_by_key(|(slot, _)| *slot);
        let mut runs_bytes = Vec::new();
        for (slot, (run_id, preset_name)) in &run_slots {
            runs_bytes.extend_from_slice(&encode_run_entry(
                *slot,
                &run_uuid_bytes(run_id),
                preset_name,
            ));
        }
        tokio::fs::write(&runs_path, &runs_bytes).await?;

        self.slots = state
            .slots
            .iter()
            .map(|(slot, (run_id, _))| (run_id.clone(), *slot))
            .collect();
        self.next_slot = run_slots.last().map_or(0, |(slot, _)| slot + 1);
        self.prev_values = state.prev_values;
        self.prev_ts = state.prev_ts;
        self.sample_count = state.sample_count;
        self.since_checkpoint = state.since_checkpoint;
        self.offset = end_offset;
        self.date = Some(today.to_string());
        self.log_file = Some(
            tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .await?,
        );
        self.idx_file = Some(
            tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&idx_path)
                .await?,
        );
        self.runs_file = Some(
            tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&runs_path)
                .await?,
        );
        Ok(())
    }
}

fn migrate_old_log(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let Some((header_len, metric_count)) = parse_header(bytes) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid legacy metrics log header",
        ));
    };
    let mut state = DecodeState::new(metric_count);
    let outcome = decode_records(
        &bytes[header_len..],
        header_len as u64,
        &mut state,
        metric_count,
        true,
    );
    let mut migrated = encode_header();
    let mut started_slots = std::collections::HashSet::new();
    let mut previous_timestamp = 0;
    let mut previous_values = vec![0.0; SELECTED_METRICS.len()];
    for raw in outcome.samples {
        if started_slots.insert(raw.slot) {
            if let Some((run_id, preset_name)) = state.slots.get(&raw.slot) {
                let mut payload = vec![RECORD_RUN_START];
                encode_varint(&mut payload, u64::from(raw.slot));
                payload.extend_from_slice(&run_uuid_bytes(run_id));
                payload.extend_from_slice(&(preset_name.len() as u16).to_le_bytes());
                payload.extend_from_slice(preset_name.as_bytes());
                migrated.extend_from_slice(&frame_record(&payload));
            }
            previous_values.fill(0.0);
        }
        let mut payload = vec![RECORD_SAMPLE];
        encode_zigzag(&mut payload, raw.timestamp_ms - previous_timestamp);
        encode_varint(&mut payload, u64::from(raw.slot));
        let mut values = raw.values;
        values.resize(SELECTED_METRICS.len(), None);
        let mut validity = vec![0u8; values.len().div_ceil(8)];
        for (index, value) in values.iter().enumerate() {
            if value.is_some() {
                validity[index / 8] |= 1 << (index % 8);
            }
        }
        payload.extend_from_slice(&validity);
        for (index, value) in values.iter().enumerate() {
            if let Some(value) = value {
                encode_xor_value(&mut payload, previous_values[index], *value);
                previous_values[index] = *value;
            }
        }
        migrated.extend_from_slice(&frame_record(&payload));
        previous_timestamp = raw.timestamp_ms;
    }
    Ok(migrated)
}

fn metrics_filename(date: &str) -> String {
    format!("metrics-{date}.mlog")
}

fn metrics_idx_filename(date: &str) -> String {
    format!("metrics-{date}.idx")
}

fn metrics_runs_filename(date: &str) -> String {
    format!("metrics-{date}.runs")
}

pub fn model_log_filename(date: &str) -> String {
    format!("model-{date}.log")
}

pub fn run_log_filename(date: &str, run_id: &str) -> String {
    format!("model-{date}-run-{run_id}.log")
}

/// Deletes daily log files dated `LOG_RETENTION_DAYS` or more before
/// `today_date` (YYYY-MM-DD). Files with unrecognised names are kept.
pub fn prune_old_logs(dir: &Path, today_date: &str) {
    let Some(today_days) = parse_date_days(today_date) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(date) = log_filename_date(&name) else {
            continue;
        };
        let Some(file_days) = parse_date_days(&date) else {
            continue;
        };
        if today_days - file_days >= LOG_RETENTION_DAYS
            && let Err(error) = std::fs::remove_file(entry.path())
        {
            eprintln!(
                "failed to delete old log {}: {error}",
                entry.path().display()
            );
        }
    }
}

fn log_filename_date(name: &str) -> Option<String> {
    let date = if let Some(rest) = name.strip_prefix("metrics-") {
        rest.strip_suffix(".mlog")
            .or_else(|| rest.strip_suffix(".idx"))
            .or_else(|| rest.strip_suffix(".runs"))
            .or_else(|| rest.strip_suffix(".csv"))
    } else if let Some(rest) = name.strip_prefix("model-") {
        rest.strip_suffix(".log")
            .map(|name| name.split_once("-run-").map_or(name, |(date, _)| date))
    } else {
        None
    }?;
    (date.len() == 10).then(|| date.to_string())
}

/// Reads the most recent samples from the daily binary logs, oldest
/// first, capped at `limit`. When `run_id` is set, only samples from
/// that run are returned.
pub fn read_recent_samples(dir: &Path, limit: usize, run_id: Option<&str>) -> MetricsResponse {
    let mut files = list_log_files(dir);
    files.sort_by_key(|file| std::cmp::Reverse(file.0));

    let mut per_file: Vec<Vec<MetricSample>> = Vec::new();
    let mut collected = 0;
    for (_, path) in &files {
        if collected >= limit {
            break;
        }
        let needed = limit - collected;
        let samples = read_file_latest(path, needed, run_id);
        collected += samples.len();
        per_file.push(samples);
    }
    let mut samples: Vec<MetricSample> = Vec::new();
    for mut file_samples in per_file.into_iter().rev() {
        samples.append(&mut file_samples);
    }
    if samples.len() > limit {
        samples.drain(0..samples.len() - limit);
    }
    MetricsResponse {
        metrics: SELECTED_METRICS.to_vec(),
        samples,
    }
}

/// Returns the newest `needed` matching samples from one day file in
/// chronological order. Segments between checkpoints are decoded from
/// newest to oldest and decoding stops once enough matching samples
/// are found, so older segments are only read when needed.
struct LogFileInfo {
    file_len: u64,
    runs_dict: HashMap<u32, (String, String)>,
    checkpoints: Vec<IdxEntry>,
    metric_count: usize,
}

/// Opens one day log for reading. Returns None when the file is missing,
/// empty, or carries an invalid header. Checkpoints come from the `.idx`
/// file when present, with an initial checkpoint synthesized at the
/// start of the records otherwise.
fn open_log_file(path: &Path) -> Option<LogFileInfo> {
    let file_len = std::fs::metadata(path)
        .map(|metadata| metadata.len())
        .ok()?;
    let prefix_len = file_len.min(8192);
    let prefix = read_range(path, 0, Some(prefix_len))?;
    let (header_len, metric_count) = parse_header(&prefix)?;
    let header_len = header_len as u64;
    if file_len <= header_len {
        return None;
    }

    let stem = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let date = stem.strip_prefix("metrics-").unwrap_or_default();
    let runs_dict = std::fs::read(path.with_file_name(metrics_runs_filename(date)))
        .map(|bytes| parse_run_entries(&bytes))
        .unwrap_or_default();
    let mut checkpoints = std::fs::read(path.with_file_name(metrics_idx_filename(date)))
        .map(|bytes| IdxEntry::decode(&bytes, metric_count))
        .unwrap_or_default();
    checkpoints.retain(|entry| entry.offset >= header_len && entry.offset < file_len);
    checkpoints.sort_by_key(|entry| entry.offset);
    if checkpoints.is_empty() || checkpoints[0].offset != header_len {
        checkpoints.insert(0, IdxEntry::initial(header_len, metric_count));
    }
    Some(LogFileInfo {
        file_len,
        runs_dict,
        checkpoints,
        metric_count,
    })
}

fn segment_state(info: &LogFileInfo, entry: &IdxEntry) -> DecodeState {
    DecodeState {
        slots: info.runs_dict.clone(),
        prev_values: entry.prev_values.clone(),
        prev_ts: entry.timestamp_ms,
        sample_count: entry.sample_count,
        since_checkpoint: 0,
    }
}

fn raw_to_sample(raw: RawSample, state: &DecodeState) -> MetricSample {
    let (run_id, preset_name) = state
        .slots
        .get(&raw.slot)
        .cloned()
        .unwrap_or_else(|| (format!("slot-{}", raw.slot), String::new()));
    let mut values = raw.values;
    values.resize(SELECTED_METRICS.len(), None);
    MetricSample {
        timestamp: format_timestamp_ms(raw.timestamp_ms),
        run_id,
        preset_name,
        values,
    }
}

fn read_file_latest(path: &Path, needed: usize, run_id: Option<&str>) -> Vec<MetricSample> {
    if needed == 0 {
        return Vec::new();
    }
    let Some(info) = open_log_file(path) else {
        return Vec::new();
    };
    let file_len = info.file_len;
    let checkpoints = &info.checkpoints;

    let mut segments_newest_first: Vec<Vec<MetricSample>> = Vec::new();
    let mut collected = 0;
    for (index, entry) in checkpoints.iter().enumerate().rev() {
        if collected >= needed {
            break;
        }
        let segment_end = checkpoints
            .get(index + 1)
            .map_or(file_len, |next| next.offset);
        if segment_end <= entry.offset {
            continue;
        }
        let Some(bytes) = read_range(path, entry.offset, Some(segment_end)) else {
            continue;
        };
        let mut state = segment_state(&info, entry);
        let outcome = decode_records(&bytes, entry.offset, &mut state, info.metric_count, true);
        let mut segment_samples = Vec::new();
        for raw in outcome.samples {
            let sample = raw_to_sample(raw, &state);
            if let Some(want) = run_id
                && sample.run_id != want
            {
                continue;
            }
            segment_samples.push(sample);
        }
        collected += segment_samples.len();
        segments_newest_first.push(segment_samples);
    }

    let mut samples = Vec::new();
    for mut segment in segments_newest_first.into_iter().rev() {
        samples.append(&mut segment);
    }
    if samples.len() > needed {
        samples.drain(0..samples.len() - needed);
    }
    samples
}

fn list_log_files(dir: &Path) -> Vec<(i64, PathBuf)> {
    let mut files: Vec<(i64, PathBuf)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(date) = name
                .strip_prefix("metrics-")
                .and_then(|rest| rest.strip_suffix(".mlog"))
            else {
                continue;
            };
            if let Some(days) = parse_date_days(date) {
                files.push((days, entry.path()));
            }
        }
    }
    files.sort_by_key(|file| file.0);
    files
}

/// Reads every sample in the retained logs whose timestamp falls in
/// the inclusive range, oldest first. Either bound can be omitted.
/// When `run_id` is set, only samples from that run are returned.
/// Decoding starts at the last checkpoint at or before `from_ms`, so
/// segments entirely before the range are not decoded.
pub fn read_range_samples(
    dir: &Path,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
    run_id: Option<&str>,
) -> Vec<MetricSample> {
    let from_day = from_ms.map(|ms| ms.div_euclid(86_400_000));
    let to_day = to_ms.map(|ms| ms.div_euclid(86_400_000));
    let mut samples = Vec::new();
    for (days, path) in list_log_files(dir) {
        if from_day.is_some_and(|first| days < first) || to_day.is_some_and(|last| days > last) {
            continue;
        }
        samples.extend(read_file_range(&path, from_ms, to_ms, run_id));
    }
    samples
}

fn read_file_range(
    path: &Path,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
    run_id: Option<&str>,
) -> Vec<MetricSample> {
    let Some(info) = open_log_file(path) else {
        return Vec::new();
    };
    let start_idx = match from_ms {
        // Strictly before `from`: a checkpoint stamped exactly at
        // `from` can already point past the sample at `from`.
        Some(from) => info
            .checkpoints
            .iter()
            .rposition(|entry| entry.timestamp_ms < from)
            .unwrap_or(0),
        None => 0,
    };
    let mut state = segment_state(&info, &info.checkpoints[start_idx]);
    let mut samples = Vec::new();
    for index in start_idx..info.checkpoints.len() {
        let entry = &info.checkpoints[index];
        let segment_end = info
            .checkpoints
            .get(index + 1)
            .map_or(info.file_len, |next| next.offset);
        if segment_end <= entry.offset {
            continue;
        }
        let Some(bytes) = read_range(path, entry.offset, Some(segment_end)) else {
            continue;
        };
        let outcome = decode_records(&bytes, entry.offset, &mut state, info.metric_count, true);
        for raw in outcome.samples {
            if from_ms.is_some_and(|from| raw.timestamp_ms < from)
                || to_ms.is_some_and(|to| raw.timestamp_ms > to)
            {
                continue;
            }
            let sample = raw_to_sample(raw, &state);
            if let Some(want) = run_id
                && sample.run_id != want
            {
                continue;
            }
            samples.push(sample);
        }
    }
    samples
}

/// True when the value has the plain `YYYY-MM-DD` shape with no time
/// part. Export handlers treat such an end bound as the last
/// millisecond of that UTC day.
pub fn is_date_only_param(value: &str) -> bool {
    let value = value.trim();
    value.len() == 10
        && value.bytes().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
}

/// Parses an export range bound into unix milliseconds. Accepted
/// shapes are a plain integer of unix milliseconds, a UTC date, and
/// `YYYY-MM-DDTHH:MM` with optional seconds, fractional seconds, a
/// trailing `Z`, or a numeric `+HH:MM` offset. Naive date times are
/// read as UTC, matching the log timestamps.
pub fn parse_timestamp_param(value: &str) -> Option<i64> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let digits = value.strip_prefix('-').unwrap_or(value);
    if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return value.parse().ok();
    }
    if is_date_only_param(value) {
        let days = parse_date_days(value)?;
        let mut parts = value.split('-');
        let year: i64 = parts.next()?.parse().ok()?;
        let month: u32 = parts.next()?.parse().ok()?;
        let day: u32 = parts.next()?.parse().ok()?;
        if civil_from_days(days) != (year, month, day) {
            return None;
        }
        return Some(days * 86_400_000);
    }
    let separator = value.find(['T', ' '])?;
    let (date_part, time_part) = value.split_at(separator);
    let time_part = &time_part[1..];
    let mut date_parts = date_part.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() {
        return None;
    }
    let days = parse_date_days(date_part)?;
    if civil_from_days(days) != (year, month, day) {
        return None;
    }

    let mut offset_ms: i64 = 0;
    let mut time_main = time_part;
    if let Some(stripped) = time_main
        .strip_suffix('Z')
        .or_else(|| time_main.strip_suffix('z'))
    {
        time_main = stripped;
    } else if let Some(pos) = time_main.find(['+', '-']) {
        let (local, offset) = time_main.split_at(pos);
        let sign: i64 = if offset.starts_with('-') { -1 } else { 1 };
        let offset_digits = &offset[1..];
        let (offset_hours, offset_minutes) = match offset_digits.split_once(':') {
            Some((hours, minutes)) => (hours.parse::<i64>().ok()?, minutes.parse::<i64>().ok()?),
            None => (offset_digits.parse::<i64>().ok()?, 0),
        };
        if offset_hours > 23 || offset_minutes > 59 {
            return None;
        }
        offset_ms = sign * (offset_hours * 3600 + offset_minutes * 60) * 1000;
        time_main = local;
    }

    let mut parts = time_main.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let second_part = parts.next().unwrap_or("0");
    if parts.next().is_some() || !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return None;
    }
    let (second_str, fraction_ms) = match second_part.split_once('.') {
        Some((seconds, fraction)) => {
            if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let padded = format!("{:0<3}", &fraction[..fraction.len().min(3)]);
            (seconds, padded.parse::<i64>().ok()?)
        }
        None => (second_part, 0),
    };
    let second: i64 = second_str.parse().ok()?;
    if !(0..60).contains(&second) {
        return None;
    }
    let within_day = ((hour * 3600 + minute * 60 + second) * 1000 + fraction_ms) - offset_ms;
    Some(days * 86_400_000 + within_day)
}

/// Renders samples as CSV with one row per sample. Missing metrics
/// become empty fields. Suitable for spreadsheets and scripts.
pub fn export_samples_csv(samples: &[MetricSample]) -> String {
    let mut out = String::from("timestamp,run_id,preset_name");
    for name in SELECTED_METRICS {
        out.push(',');
        out.push_str(name);
    }
    out.push('\n');
    for sample in samples {
        out.push_str(&csv_escape(&sample.timestamp));
        out.push(',');
        out.push_str(&csv_escape(&sample.run_id));
        out.push(',');
        out.push_str(&csv_escape(&sample.preset_name));
        for value in &sample.values {
            out.push(',');
            if let Some(value) = value {
                out.push_str(&format!("{value}"));
            }
        }
        out.push('\n');
    }
    out
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn read_range(path: &Path, start: u64, end: Option<u64>) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut buffer = Vec::new();
    match end {
        Some(end) => {
            let len = usize::try_from(end.checked_sub(start)?).ok()?;
            buffer = vec![0u8; len];
            file.read_exact(&mut buffer).ok()?;
        }
        None => {
            file.read_to_end(&mut buffer).ok()?;
        }
    }
    Some(buffer)
}

/// Formats a unix millisecond timestamp as UTC ISO 8601 with
/// millisecond precision, such as `2023-11-14T22:13:20.000Z`.
pub fn format_timestamp_ms(timestamp_ms: i64) -> String {
    let days = timestamp_ms.div_euclid(86_400_000);
    let within_day = timestamp_ms.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        within_day / 3_600_000,
        (within_day / 60_000) % 60,
        (within_day / 1_000) % 60,
        within_day % 1_000,
    )
}

/// Returns the UTC date of a unix millisecond timestamp as YYYY-MM-DD.
pub fn date_string_ms(timestamp_ms: i64) -> String {
    let (year, month, day) = civil_from_days(timestamp_ms.div_euclid(86_400_000));
    format!("{year:04}-{month:02}-{day:02}")
}

fn parse_date_days(date: &str) -> Option<i64> {
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

// Civil date conversions after Howard Hinnant's algorithms.
// Day counts are relative to 1970-01-01.

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 } as i64;
    let day_of_year = (153 * month_prime + 2) / 5 + day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

#[cfg(test)]
mod tests;
