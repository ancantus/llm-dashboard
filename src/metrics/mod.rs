use std::time::Duration;

pub const SCRAPE_INTERVAL: Duration = Duration::from_secs(5);
pub const HISTORY_RETENTION: Duration = Duration::from_secs(90 * 24 * 60 * 60);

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
