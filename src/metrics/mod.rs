use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::{
    runtime::{ProcessState, RuntimeManager},
    storage::{SqlitePool, presets},
};

/// Default scrape interval. Matches the prototype PowerShell collector.
/// The dashboard config can override it with `--metrics-interval`.
pub const SCRAPE_INTERVAL: Duration = Duration::from_secs(60);

/// Daily log files older than this many days are deleted.
pub const LOG_RETENTION_DAYS: i64 = 7;

/// Retry delay after a failed scrape, so a model that is still loading
/// does not wait a full scrape interval for its first sample.
const FAILED_SCRAPE_RETRY: Duration = Duration::from_secs(5);

const POLL_INTERVAL: Duration = Duration::from_secs(1);
const MAX_METRICS_BODY_BYTES: usize = 4 * 1024 * 1024;

/// Metric names logged from the llama.cpp Prometheus endpoint, in log
/// column order. The first seven are the ones the prototype collector
/// recorded. Names are written with the `llamacpp:` prefix on the wire.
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

const LOG_MAGIC: &[u8; 8] = b"LLMMET01";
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
    SELECTED_METRICS
        .iter()
        .map(|name| parse_metric(body, name))
        .collect()
}

fn parse_metric(body: &str, name: &str) -> Option<f64> {
    let prefix = format!("llamacpp:{name}");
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
            return Some(value);
        }
    }
    None
}

/// Fetches `http://host:port/metrics` with a raw TCP request, following
/// the pattern the runtime health check uses. Returns the body on a 200
/// response and `None` on any failure.
pub async fn fetch_metrics(host: &str, port: u16) -> Option<String> {
    let connect_host = if host == "0.0.0.0" || host == "::" {
        "127.0.0.1"
    } else {
        host
    };
    let fetch = async {
        let mut stream = TcpStream::connect((connect_host, port)).await.ok()?;
        stream
            .write_all(b"GET /metrics HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .ok()?;
        let mut raw: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match stream.read(&mut chunk).await {
                Ok(0) => break,
                Ok(count) => {
                    raw.extend_from_slice(&chunk[..count]);
                    if raw.len() > MAX_METRICS_BODY_BYTES {
                        return None;
                    }
                }
                Err(_) => return None,
            }
        }
        Some(raw)
    };
    let raw = tokio::time::timeout(Duration::from_secs(5), fetch)
        .await
        .ok()??;
    let text = String::from_utf8_lossy(&raw);
    let mut parts = text.splitn(2, "\r\n\r\n");
    let head = parts.next()?;
    let status = head.lines().next()?;
    if status.split_whitespace().nth(1) != Some("200") {
        return None;
    }
    let body = parts.next().unwrap_or("");
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        Some(String::from_utf8_lossy(&dechunk(body.as_bytes())).into_owned())
    } else {
        Some(body.to_string())
    }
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
            if active_run.as_deref() != Some(run_id.as_str()) {
                active_run = Some(run_id.clone());
                next_attempt = Instant::now();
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

            match fetch_metrics(&llama_host, llama_port).await {
                Some(body) => {
                    let sample = BinarySample {
                        timestamp_ms: now_unix_ms(),
                        run_id: run_id.clone(),
                        preset_name,
                        values: parse_metrics(&body),
                    };
                    if let Err(error) = writer.append(&sample).await {
                        eprintln!("failed to write metrics sample: {error}");
                    }
                    next_attempt = Instant::now() + interval;
                }
                None => {
                    eprintln!("metrics scrape of {llama_host}:{llama_port} failed; will retry");
                    next_attempt = Instant::now() + FAILED_SCRAPE_RETRY.min(interval);
                }
            }
        }
    });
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

/// Returns the header length in bytes when the header is valid and
/// names exactly the selected metrics.
fn parse_header(bytes: &[u8]) -> Option<usize> {
    let mut reader = SliceReader::new(bytes);
    if reader.take(LOG_MAGIC.len())? != LOG_MAGIC.as_slice() {
        return None;
    }
    if reader.u32_le()? as usize != SELECTED_METRICS.len() {
        return None;
    }
    for expected in SELECTED_METRICS {
        let len = usize::from(reader.u16_le()?);
        if reader.take(len)? != expected.as_bytes() {
            return None;
        }
    }
    Some(reader.pos)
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
    fn initial(offset: u64) -> Self {
        Self {
            timestamp_ms: 0,
            offset,
            sample_count: 0,
            prev_values: vec![0.0; SELECTED_METRICS.len()],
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

    fn decode(bytes: &[u8]) -> Vec<Self> {
        bytes
            .as_chunks::<IDX_ENTRY_SIZE>()
            .0
            .iter()
            .filter_map(|chunk| {
                let mut reader = SliceReader::new(chunk);
                let timestamp_ms = i64::from_le_bytes(reader.take(8)?.try_into().ok()?);
                let offset = u64::from_le_bytes(reader.take(8)?.try_into().ok()?);
                let sample_count = u64::from_le_bytes(reader.take(8)?.try_into().ok()?);
                let mut prev_values = Vec::with_capacity(SELECTED_METRICS.len());
                for _ in 0..SELECTED_METRICS.len() {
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
    fn new() -> Self {
        Self {
            slots: HashMap::new(),
            prev_values: vec![0.0; SELECTED_METRICS.len()],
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
                state.prev_values = vec![0.0; SELECTED_METRICS.len()];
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
                let Some(validity) = reader.u16_le() else {
                    break;
                };
                let mut next_prev = state.prev_values.clone();
                let mut values = Vec::with_capacity(SELECTED_METRICS.len());
                let mut ok = true;
                for (index, slot_value) in next_prev.iter_mut().enumerate() {
                    if validity & (1u16 << index) != 0 {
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
        let mut validity = 0u16;
        for (index, value) in sample.values.iter().enumerate() {
            if value.is_some() {
                validity |= 1u16 << index;
            }
        }
        payload.extend_from_slice(&validity.to_le_bytes());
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

        let existing = tokio::fs::read(&log_path).await.unwrap_or_default();
        let (state, checkpoints, end_offset) = if existing.is_empty() {
            let header = encode_header();
            tokio::fs::write(&log_path, &header).await?;
            (
                DecodeState::new(),
                vec![IdxEntry::initial(header.len() as u64)],
                header.len() as u64,
            )
        } else {
            let Some(header_len) = parse_header(&existing) else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid metrics log header in {}", log_path.display()),
                ));
            };
            let mut scan_state = DecodeState::new();
            let outcome = decode_records(
                &existing[header_len..],
                header_len as u64,
                &mut scan_state,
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
            let mut entries = vec![IdxEntry::initial(header_len as u64)];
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
    let header_len = parse_header(&prefix)? as u64;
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
        .map(|bytes| IdxEntry::decode(&bytes))
        .unwrap_or_default();
    checkpoints.retain(|entry| entry.offset >= header_len && entry.offset < file_len);
    checkpoints.sort_by_key(|entry| entry.offset);
    if checkpoints.is_empty() || checkpoints[0].offset != header_len {
        checkpoints.insert(0, IdxEntry::initial(header_len));
    }
    Some(LogFileInfo {
        file_len,
        runs_dict,
        checkpoints,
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
    MetricSample {
        timestamp: format_timestamp_ms(raw.timestamp_ms),
        run_id,
        preset_name,
        values: raw.values,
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
        let outcome = decode_records(&bytes, entry.offset, &mut state, true);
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
        let outcome = decode_records(&bytes, entry.offset, &mut state, true);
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
mod tests {
    use super::*;

    const SAMPLE_BODY: &str = "\
# HELP llamacpp:prompt_tokens_total Total prompt tokens processed.
llamacpp:prompt_tokens_total_extra 999
llamacpp:prompt_tokens_total 1234
llamacpp:prompt_tokens_cached_total 100
llamacpp:prompt_seconds_total 1.25e2
llamacpp:tokens_predicted_total 5678
llamacpp:tokens_predicted_seconds_total 42.5
llamacpp:requests_processing{slot=\"1\"} 2
llamacpp:n_tokens_max 8192
llamacpp:kv_preemptions_total 3
";

    fn temp_log_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "llm-dashboard-metrics-test-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).expect("create temp log dir");
        dir
    }

    fn sample(
        timestamp_ms: i64,
        run_id: &str,
        preset: &str,
        values: Vec<Option<f64>>,
    ) -> BinarySample {
        BinarySample {
            timestamp_ms,
            run_id: run_id.to_string(),
            preset_name: preset.to_string(),
            values,
        }
    }

    #[test]
    fn parses_selected_metrics_in_order() {
        let values = parse_metrics(SAMPLE_BODY);
        assert_eq!(values.len(), SELECTED_METRICS.len());
        assert_eq!(values[0], Some(1234.0));
        assert_eq!(values[1], Some(100.0));
        assert_eq!(values[2], Some(125.0));
        assert_eq!(values[3], Some(5678.0));
        assert_eq!(values[4], Some(42.5));
        // Absent metrics stay unavailable instead of reading as zero.
        assert_eq!(values[5], None);
        assert_eq!(values[7], Some(2.0));
        assert_eq!(values[9], Some(8192.0));
        assert_eq!(values[12], Some(3.0));
        assert_eq!(values[13], None);
    }

    #[test]
    fn formats_epoch_timestamps() {
        assert_eq!(format_timestamp_ms(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            format_timestamp_ms(1_700_000_000_123),
            "2023-11-14T22:13:20.123Z"
        );
        assert_eq!(date_string_ms(1_700_000_000_123), "2023-11-14");
        assert_eq!(format_timestamp_ms(-1), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn crc32_matches_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn varints_round_trip() {
        for value in [
            i64::MIN,
            -1_000_000,
            -1,
            0,
            1,
            63,
            64,
            300,
            1_700_000_000_000,
            i64::MAX,
        ] {
            let mut out = Vec::new();
            encode_zigzag(&mut out, value);
            let mut reader = SliceReader::new(&out);
            assert_eq!(reader.zigzag(), Some(value));
            assert!(reader.is_done());
        }
        for value in [0u64, 127, 128, 16_384, u64::MAX] {
            let mut out = Vec::new();
            encode_varint(&mut out, value);
            let mut reader = SliceReader::new(&out);
            assert_eq!(reader.varint(), Some(value));
            assert!(reader.is_done());
        }
    }

    #[test]
    fn xor_values_round_trip_against_previous() {
        let sequence = [0.0, 0.0, 1.5, 1.5, 42.25, 42.25, 1e20, -3.5, 8192.0];
        let mut out = Vec::new();
        let mut previous = 0.0;
        for value in sequence {
            encode_xor_value(&mut out, previous, value);
            previous = value;
        }
        let mut reader = SliceReader::new(&out);
        let mut previous = 0.0;
        for expected in sequence {
            let decoded = reader.xor_value(previous).expect("decode xor value");
            assert_eq!(decoded, expected);
            previous = decoded;
        }
        assert!(reader.is_done());
    }

    #[test]
    fn dechunks_response_bodies() {
        let body = b"5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(dechunk(body), b"hello world");
    }

    #[test]
    fn prune_deletes_files_at_retention_age() {
        let dir = temp_log_dir();
        for name in [
            "metrics-2026-01-10.mlog",
            "metrics-2026-01-10.idx",
            "metrics-2026-01-04.mlog",
            "metrics-2026-01-03.mlog",
            "metrics-2026-01-03.idx",
            "metrics-2026-01-03.runs",
            "model-2026-01-03.log",
            "model-2026-01-09.log",
            "notes.txt",
            "metrics-bad.mlog",
        ] {
            std::fs::write(dir.join(name), "x").expect("write fixture");
        }
        prune_old_logs(&dir, "2026-01-10");
        // Today plus the previous six days are kept (7 daily files).
        assert!(dir.join("metrics-2026-01-10.mlog").exists());
        assert!(dir.join("metrics-2026-01-04.mlog").exists());
        assert!(dir.join("model-2026-01-09.log").exists());
        assert!(!dir.join("metrics-2026-01-03.mlog").exists());
        assert!(!dir.join("metrics-2026-01-03.idx").exists());
        assert!(!dir.join("metrics-2026-01-03.runs").exists());
        assert!(!dir.join("model-2026-01-03.log").exists());
        assert!(dir.join("notes.txt").exists());
        assert!(dir.join("metrics-bad.mlog").exists());
        std::fs::remove_dir_all(&dir).expect("remove temp log dir");
    }

    #[tokio::test]
    async fn writer_reader_round_trip_across_days_and_runs() {
        let dir = temp_log_dir();
        let mut writer = DailyBinaryWriter::new(dir.clone());
        let run_a = uuid::Uuid::new_v4().to_string();
        let run_b = uuid::Uuid::new_v4().to_string();
        let mut first = vec![None; SELECTED_METRICS.len()];
        first[0] = Some(100.0);
        first[3] = Some(50.0);
        writer
            .append(&sample(0, &run_a, "preset-a", first.clone()))
            .await
            .expect("append first sample");
        let mut second = first.clone();
        second[0] = Some(200.0);
        second[3] = Some(75.5);
        writer
            .append(&sample(60_000, &run_a, "preset-a", second))
            .await
            .expect("append second sample");
        let mut third = vec![None; SELECTED_METRICS.len()];
        third[0] = Some(10.0);
        writer
            .append(&sample(86_400_000, &run_b, "preset-b", third))
            .await
            .expect("append next day sample");

        assert!(dir.join("metrics-1970-01-01.mlog").exists());
        assert!(dir.join("metrics-1970-01-01.idx").exists());
        assert!(dir.join("metrics-1970-01-01.runs").exists());
        assert!(dir.join("metrics-1970-01-02.mlog").exists());

        let all = read_recent_samples(&dir, 10, None);
        assert_eq!(all.samples.len(), 3);
        assert_eq!(all.samples[0].run_id, run_a);
        assert_eq!(all.samples[0].preset_name, "preset-a");
        assert_eq!(all.samples[0].values[0], Some(100.0));
        assert_eq!(all.samples[1].values[3], Some(75.5));
        assert_eq!(all.samples[1].values[1], None);
        assert_eq!(all.samples[2].run_id, run_b);
        assert_eq!(all.samples[2].preset_name, "preset-b");

        let latest_two = read_recent_samples(&dir, 2, None);
        assert_eq!(latest_two.samples.len(), 2);
        assert_eq!(latest_two.samples[0].values[0], Some(200.0));
        assert_eq!(latest_two.samples[1].values[0], Some(10.0));

        let filtered = read_recent_samples(&dir, 10, Some(&run_a));
        assert_eq!(filtered.samples.len(), 2);
        assert!(filtered.samples.iter().all(|s| s.run_id == run_a));
        std::fs::remove_dir_all(&dir).expect("remove temp log dir");
    }

    #[tokio::test]
    async fn reader_seeks_from_checkpoints_for_latest_rows() {
        let dir = temp_log_dir();
        let run_id = uuid::Uuid::new_v4().to_string();
        let mut writer = DailyBinaryWriter::new(dir.clone());
        for index in 0..600i64 {
            let mut values = vec![None; SELECTED_METRICS.len()];
            values[3] = Some(index as f64);
            writer
                .append(&sample(index * 1_000, &run_id, "preset", values))
                .await
                .expect("append sample");
        }
        let idx_len = std::fs::metadata(dir.join("metrics-1970-01-01.idx"))
            .expect("read idx metadata")
            .len();
        assert!(idx_len >= 3 * IDX_ENTRY_SIZE as u64);

        let latest = read_recent_samples(&dir, 10, None);
        assert_eq!(latest.samples.len(), 10);
        assert_eq!(latest.samples[0].values[3], Some(590.0));
        assert_eq!(latest.samples[9].values[3], Some(599.0));

        let spanning = read_recent_samples(&dir, 300, None);
        assert_eq!(spanning.samples.len(), 300);
        assert_eq!(spanning.samples[0].values[3], Some(300.0));
        assert_eq!(spanning.samples[299].values[3], Some(599.0));
        std::fs::remove_dir_all(&dir).expect("remove temp log dir");
    }

    #[test]
    fn parses_export_timestamp_params() {
        // 2023-11-14T22:13:20Z is unix 1700000000 seconds.
        assert_eq!(
            parse_timestamp_param("1700000000123"),
            Some(1_700_000_000_123)
        );
        assert_eq!(parse_timestamp_param("2023-11-14"), Some(1_699_920_000_000));
        assert_eq!(
            parse_timestamp_param("2023-11-14T22:13"),
            Some(1_699_999_980_000)
        );
        assert_eq!(
            parse_timestamp_param("2023-11-14T22:13:20.123Z"),
            Some(1_700_000_000_123)
        );
        assert_eq!(
            parse_timestamp_param("2023-11-15T00:13:20+02:00"),
            Some(1_700_000_000_000)
        );
        assert_eq!(parse_timestamp_param("2023-02-31"), None);
        assert_eq!(parse_timestamp_param("2023-11-14T25:00"), None);
        assert_eq!(parse_timestamp_param("garbage"), None);
        assert_eq!(parse_timestamp_param(""), None);
        assert!(is_date_only_param("2023-11-14"));
        assert!(!is_date_only_param("2023-11-14T22:13"));
    }

    #[test]
    fn csv_export_quotes_and_leaves_missing_empty() {
        let mut sample = sample(
            0,
            "run-1",
            "preset, \"x\"",
            vec![None; SELECTED_METRICS.len()],
        );
        sample.values[0] = Some(1234.0);
        let csv = export_samples_csv(&[MetricSample {
            timestamp: format_timestamp_ms(sample.timestamp_ms),
            run_id: sample.run_id.clone(),
            preset_name: sample.preset_name.clone(),
            values: sample.values.clone(),
        }]);
        let mut lines = csv.lines();
        assert!(
            lines
                .next()
                .expect("header")
                .starts_with("timestamp,run_id,preset_name,prompt_tokens_total,")
        );
        let row = lines.next().expect("row");
        assert!(row.contains("\"preset, \"\"x\"\"\""), "row was: {row}");
        assert!(
            row.ends_with("1234") || row.contains(",1234,"),
            "row was: {row}"
        );
        assert!(row.ends_with(','));
    }

    #[tokio::test]
    async fn range_reads_filter_by_time_and_run() {
        let dir = temp_log_dir();
        let run_a = uuid::Uuid::new_v4().to_string();
        let run_b = uuid::Uuid::new_v4().to_string();
        let mut writer = DailyBinaryWriter::new(dir.clone());
        for (index, run) in [(0i64, &run_a), (60_000, &run_a), (120_000, &run_b)] {
            let mut values = vec![None; SELECTED_METRICS.len()];
            values[0] = Some(index as f64);
            writer
                .append(&sample(index, run, "preset", values))
                .await
                .expect("append sample");
        }
        let in_window = read_range_samples(&dir, Some(60_000), Some(120_000), None);
        assert_eq!(in_window.len(), 2);
        assert_eq!(in_window[0].values[0], Some(60_000.0));
        let only_b = read_range_samples(&dir, None, None, Some(&run_b));
        assert_eq!(only_b.len(), 1);
        assert_eq!(only_b[0].run_id, run_b);
        let empty = read_range_samples(&dir, Some(1), Some(2), None);
        assert!(empty.is_empty());
        std::fs::remove_dir_all(&dir).expect("remove temp log dir");
    }

    #[tokio::test]
    async fn torn_tail_record_is_truncated_on_reopen() {
        let dir = temp_log_dir();
        let run_id = uuid::Uuid::new_v4().to_string();
        {
            let mut writer = DailyBinaryWriter::new(dir.clone());
            for index in 0..3i64 {
                let mut values = vec![None; SELECTED_METRICS.len()];
                values[0] = Some(index as f64);
                writer
                    .append(&sample(index * 1_000, &run_id, "preset", values))
                    .await
                    .expect("append sample");
            }
        }
        // Simulate a half written record from a crash mid append.
        use std::io::Write as _;
        let log_path = dir.join("metrics-1970-01-01.mlog");
        let garbage = frame_record(&[RECORD_SAMPLE, 0x01, 0x02]);
        std::fs::OpenOptions::new()
            .append(true)
            .open(&log_path)
            .expect("open log for garbage")
            .write_all(&garbage[..garbage.len() - 2])
            .expect("append torn record");
        let before = read_recent_samples(&dir, 10, None);
        assert_eq!(before.samples.len(), 3);

        let mut writer = DailyBinaryWriter::new(dir.clone());
        let mut values = vec![None; SELECTED_METRICS.len()];
        values[0] = Some(99.0);
        writer
            .append(&sample(3_000, &run_id, "preset", values))
            .await
            .expect("append after torn tail");
        let after = read_recent_samples(&dir, 10, None);
        assert_eq!(after.samples.len(), 4);
        assert_eq!(after.samples[3].values[0], Some(99.0));
        std::fs::remove_dir_all(&dir).expect("remove temp log dir");
    }
}
