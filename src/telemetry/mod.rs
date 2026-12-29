use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "availability", content = "value", rename_all = "snake_case")]
pub enum Measurement<T> {
    Available(T),
    Unavailable,
}

#[derive(Clone, Debug, Serialize)]
pub struct HostSnapshot {
    pub sampled_at_unix_ms: u128,
    pub cpu_percent: Measurement<f32>,
    pub memory_used_bytes: Measurement<u64>,
    pub gpu_percent: Measurement<f32>,
    pub vram_used_bytes: Measurement<u64>,
    pub disk_read_bytes_per_second: Measurement<u64>,
    pub disk_write_bytes_per_second: Measurement<u64>,
}
