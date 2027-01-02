use super::*;
use crate::telemetry::GPU_METRICS;

const SAMPLE_BODY: &str = "\
# HELP llamacpp:prompt_tokens_total Total prompt tokens processed.
llamacpp:prompt_tokens_total_extra 999
llamacpp:prompt_tokens_total 1234
llamacpp:prompt_tokens_cached_total 100
llamacpp:prompt_seconds_total 1.25e2
llamacpp:tokens_predicted_total 5678
llamacpp:tokens_predicted_seconds_total 42.5
llamacpp:requests_processing{slot=\"1\"} 2
llamacpp:requests_processing{slot=\"2\"} 3
llamacpp:requests_deferred{slot=\"1\"} 4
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

fn sample(timestamp_ms: i64, run_id: &str, preset: &str, values: Vec<Option<f64>>) -> BinarySample {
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
    assert_eq!(values[7], Some(5.0));
    assert_eq!(values[8], Some(4.0));
    assert_eq!(values[9], Some(8192.0));
    assert_eq!(values[12], Some(3.0));
    assert_eq!(values[13], None);
    assert!(values[14..].iter().all(Option::is_none));
}

#[test]
fn system_sampler_produces_all_host_measurements() {
    let mut sampler = SystemSampler::new();
    let process_id = std::process::id();
    let (values, gpu_values) = sampler.sample(Some(process_id), "");
    assert_eq!(
        values.len(),
        SELECTED_METRICS.len() - LEGACY_METRICS.len() - 6 - GPU_METRICS.len()
    );
    assert_eq!(gpu_values.len(), GPU_METRICS.len());
    assert!(values.iter().flatten().all(|value| value.is_finite()));
    assert!(gpu_values.iter().flatten().all(|value| value.is_finite()));
    eprintln!("gpu values on this host: {gpu_values:?}");
    let process_count = SELECTED_METRICS
        .iter()
        .position(|name| *name == "process_count")
        .expect("process count metric")
        - LEGACY_METRICS.len();
    assert!(values[process_count].is_some_and(|count| count >= 1.0));
    assert!(
        sampler
            .system
            .process(Pid::from_u32(process_id))
            .is_some_and(|process| !process.cmd().is_empty())
    );
}

#[test]
fn identifies_service_managed_model_server_by_alias() {
    assert!(is_model_server(
        "llama-server.exe",
        &[
            "--port".into(),
            "5001".into(),
            "--alias".into(),
            "test-model".into(),
        ],
        "test-model",
    ));
    assert!(is_model_server(
        "C:\\models\\LLAMA-SERVER.EXE",
        &["--alias=test-model, other".into()],
        "test-model",
    ));
    assert!(is_model_server(
        "llama.exe",
        &[
            "C:\\models\\llama.exe".into(),
            "serve".into(),
            "--port".into(),
            "5001".into(),
            "--alias".into(),
            "test-model".into(),
        ],
        "test-model",
    ));
    assert!(!is_model_server(
        "llama-server.exe",
        &["--alias".into(), "other-model".into()],
        "test-model",
    ));
    assert!(!is_model_server(
        "llama.exe",
        &[
            "C:\\models\\llama.exe".into(),
            "chat".into(),
            "--alias".into(),
            "test-model".into(),
        ],
        "test-model",
    ));
    assert!(!is_model_server(
        "llama-server.exe",
        &["--alias".into(), "test-model".into()],
        "",
    ));
}

#[test]
fn selected_metrics_end_with_gpu_metrics() {
    let gpu_start = SELECTED_METRICS.len() - GPU_METRICS.len();
    assert_eq!(&SELECTED_METRICS[gpu_start..], GPU_METRICS);
    // Earlier log generations are prefixes, so migration by position
    // keeps every old column aligned and the new GPU columns empty.
    assert_eq!(
        &SELECTED_METRICS[..PREVIOUS_METRICS.len()],
        PREVIOUS_METRICS
    );
    assert!(PREVIOUS_METRICS.starts_with(OLDER_METRICS));
    assert!(OLDER_METRICS.starts_with(LEGACY_METRICS));
}

#[test]
fn failed_scrapes_are_saved_with_health_and_runtime_counters() {
    let status = crate::runtime::RuntimeStatus {
        state: crate::runtime::ProcessState::Running,
        active_run_id: Some("run".into()),
        active_preset_id: Some("preset".into()),
        process_id: Some(123),
        restart_count: 2,
        last_exit_code: Some(137),
        message: None,
    };
    let host_metric_count = SELECTED_METRICS.len() - LEGACY_METRICS.len() - 6 - GPU_METRICS.len();
    let values = sample_values(
        None,
        (vec![None; host_metric_count], vec![None; GPU_METRICS.len()]),
        &status,
        false,
        Duration::from_millis(125),
        3,
        2,
    );
    let metric = |name| {
        let index = SELECTED_METRICS
            .iter()
            .position(|candidate| *candidate == name)
            .expect("metric exists");
        values[index]
    };

    assert!(values[..LEGACY_METRICS.len()].iter().all(Option::is_none));
    assert_eq!(metric("process_restart_count"), Some(2.0));
    assert_eq!(metric("process_last_exit_code"), Some(137.0));
    assert_eq!(metric("llama_metrics_scrape_success"), Some(0.0));
    assert_eq!(metric("llama_metrics_scrape_duration_ms"), Some(125.0));
    assert_eq!(metric("llama_metrics_scrape_successes_total"), Some(3.0));
    assert_eq!(metric("llama_metrics_scrape_failures_total"), Some(2.0));
    assert_eq!(metric("gpu_utilization_percent"), None);
}

#[test]
fn migrates_older_v2_logs_with_host_metrics() {
    let run_id = uuid::Uuid::new_v4().to_string();
    let mut older = Vec::from(OLDER_LOG_MAGIC.as_slice());
    older.extend_from_slice(&(OLDER_METRICS.len() as u32).to_le_bytes());
    for name in OLDER_METRICS {
        older.extend_from_slice(&(name.len() as u16).to_le_bytes());
        older.extend_from_slice(name.as_bytes());
    }

    let mut start = vec![RECORD_RUN_START];
    encode_varint(&mut start, 0);
    start.extend_from_slice(&run_uuid_bytes(&run_id));
    start.extend_from_slice(&(6u16).to_le_bytes());
    start.extend_from_slice(b"preset");
    older.extend_from_slice(&frame_record(&start));

    let mut payload = vec![RECORD_SAMPLE];
    encode_zigzag(&mut payload, 500);
    encode_varint(&mut payload, 0);
    let mut validity = vec![0u8; OLDER_METRICS.len().div_ceil(8)];
    validity[0] = 1;
    validity[14 / 8] |= 1 << (14 % 8);
    payload.extend_from_slice(&validity);
    let mut previous_values = vec![0.0; OLDER_METRICS.len()];
    for (index, value) in [(0, 123.0), (14, 75.0)] {
        encode_xor_value(&mut payload, previous_values[index], value);
        previous_values[index] = value;
    }
    older.extend_from_slice(&frame_record(&payload));

    let migrated = migrate_old_log(&older).expect("migrate v2 log");
    let (header_len, metric_count) = parse_header(&migrated).expect("parse migrated header");
    assert_eq!(metric_count, SELECTED_METRICS.len());
    let mut state = DecodeState::new(metric_count);
    let outcome = decode_records(
        &migrated[header_len..],
        header_len as u64,
        &mut state,
        metric_count,
        true,
    );
    assert_eq!(outcome.samples.len(), 1);
    assert_eq!(outcome.samples[0].values[0], Some(123.0));
    assert_eq!(outcome.samples[0].values[14], Some(75.0));
    let gpu_index = SELECTED_METRICS
        .iter()
        .position(|name| *name == "gpu_utilization_percent")
        .expect("gpu metric");
    assert_eq!(outcome.samples[0].values[gpu_index], None);
}

#[test]
fn parses_linux_process_counters_with_delimited_command_names() {
    assert_eq!(
        process_faults("42 (llama (server)) R 1 2 3 4 5 6 7 11 12 13"),
        Some((7, 12))
    );
    assert_eq!(
        proc_status_counter("Name:\tllama\nThreads:\t9\n", "Threads"),
        Some(9)
    );
    assert_eq!(
        proc_counter(Some("pswpin 23\npswpout 4\n"), "pswpin"),
        Some(23)
    );
}

#[test]
fn migrates_legacy_logs_and_preserves_samples() {
    let run_a = uuid::Uuid::new_v4().to_string();
    let run_b = uuid::Uuid::new_v4().to_string();
    let mut legacy = Vec::from(LEGACY_LOG_MAGIC.as_slice());
    legacy.extend_from_slice(&(LEGACY_METRICS.len() as u32).to_le_bytes());
    for name in LEGACY_METRICS {
        legacy.extend_from_slice(&(name.len() as u16).to_le_bytes());
        legacy.extend_from_slice(name.as_bytes());
    }

    let mut previous_values = 0.0;
    let mut previous_timestamp = 0;
    for (slot, run_id, value) in [(0u32, &run_a, 10.0), (1, &run_b, 20.0), (0, &run_a, 30.0)] {
        if (slot == 0 && previous_timestamp == 0) || (slot == 1 && previous_timestamp == 100) {
            let mut start = vec![RECORD_RUN_START];
            encode_varint(&mut start, u64::from(slot));
            start.extend_from_slice(&run_uuid_bytes(run_id));
            let name = if slot == 0 { "preset-a" } else { "preset-b" };
            start.extend_from_slice(&(name.len() as u16).to_le_bytes());
            start.extend_from_slice(name.as_bytes());
            legacy.extend_from_slice(&frame_record(&start));
            previous_values = 0.0;
        }
        let timestamp = previous_timestamp + 100;
        let mut payload = vec![RECORD_SAMPLE];
        encode_zigzag(&mut payload, timestamp - previous_timestamp);
        encode_varint(&mut payload, u64::from(slot));
        payload.extend_from_slice(&1u16.to_le_bytes());
        encode_xor_value(&mut payload, previous_values, value);
        legacy.extend_from_slice(&frame_record(&payload));
        previous_values = value;
        previous_timestamp = timestamp;
    }

    let migrated = migrate_old_log(&legacy).expect("migrate legacy log");
    let (header_len, metric_count) = parse_header(&migrated).expect("parse migrated header");
    assert_eq!(metric_count, SELECTED_METRICS.len());
    let mut state = DecodeState::new(metric_count);
    let outcome = decode_records(
        &migrated[header_len..],
        header_len as u64,
        &mut state,
        metric_count,
        true,
    );
    assert_eq!(outcome.samples.len(), 3);
    assert_eq!(outcome.samples[0].values[0], Some(10.0));
    assert_eq!(outcome.samples[1].values[0], Some(20.0));
    assert_eq!(outcome.samples[2].values[0], Some(30.0));
    assert_eq!(outcome.samples[2].values[LEGACY_METRICS.len()], None);
}

#[test]
fn migrates_previous_logs_with_host_metrics() {
    let run_id = uuid::Uuid::new_v4().to_string();
    let mut previous = Vec::from(PREVIOUS_LOG_MAGIC.as_slice());
    previous.extend_from_slice(&(PREVIOUS_METRICS.len() as u32).to_le_bytes());
    for name in PREVIOUS_METRICS {
        previous.extend_from_slice(&(name.len() as u16).to_le_bytes());
        previous.extend_from_slice(name.as_bytes());
    }

    let mut start = vec![RECORD_RUN_START];
    encode_varint(&mut start, 0);
    start.extend_from_slice(&run_uuid_bytes(&run_id));
    let preset_name = "preset";
    start.extend_from_slice(&(preset_name.len() as u16).to_le_bytes());
    start.extend_from_slice(preset_name.as_bytes());
    previous.extend_from_slice(&frame_record(&start));

    let mut payload = vec![RECORD_SAMPLE];
    encode_zigzag(&mut payload, 500);
    encode_varint(&mut payload, 0);
    let mut validity = vec![0u8; PREVIOUS_METRICS.len().div_ceil(8)];
    validity[0] = 1;
    validity[14 / 8] |= 1 << (14 % 8);
    validity[20 / 8] |= 1 << (20 % 8);
    payload.extend_from_slice(&validity);
    let mut previous_values = vec![0.0; PREVIOUS_METRICS.len()];
    for (index, value) in [(0, 123.0), (14, 75.0), (20, 2.0)] {
        encode_xor_value(&mut payload, previous_values[index], value);
        previous_values[index] = value;
    }
    previous.extend_from_slice(&frame_record(&payload));

    let migrated = migrate_old_log(&previous).expect("migrate previous log");
    let (header_len, metric_count) = parse_header(&migrated).expect("parse migrated header");
    let mut state = DecodeState::new(metric_count);
    let outcome = decode_records(
        &migrated[header_len..],
        header_len as u64,
        &mut state,
        metric_count,
        true,
    );
    assert_eq!(outcome.samples.len(), 1);
    assert_eq!(outcome.samples[0].values[0], Some(123.0));
    assert_eq!(outcome.samples[0].values[14], Some(75.0));
    assert_eq!(outcome.samples[0].values[20], Some(2.0));
    assert_eq!(outcome.samples[0].values[21], None);
}

#[test]
fn encodes_model_name_for_router_metrics_query() {
    assert_eq!(encode_query_component("my model"), "my%20model");
    assert_eq!(
        encode_query_component("org/model:Q4_K_M"),
        "org%2Fmodel%3AQ4_K_M"
    );
    assert_eq!(encode_query_component("gemma-3.1~it"), "gemma-3.1~it");
}

#[tokio::test]
async fn fetches_metrics_through_router_with_model_query() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind test listener");
    let port = listener.local_addr().expect("get listener address").port();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept request");
        let mut request = [0u8; 512];
        let count = stream.read(&mut request).await.expect("read request");
        let request = String::from_utf8_lossy(&request[..count]);
        assert!(request.starts_with("GET /metrics?model=org%2Fmodel%3AQ4_K_M HTTP/1.0\r\n"));
        stream
            .write_all(b"HTTP/1.0 200 OK\r\nContent-Length: 4\r\n\r\ntest")
            .await
            .expect("write response");
    });

    let body = fetch_metrics("127.0.0.1", port, "org/model:Q4_K_M")
        .await
        .expect("fetch metrics");
    assert_eq!(body, "test");
    server.await.expect("finish test server");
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
fn response_completion_follows_headers() {
    assert!(response_complete(
        b"HTTP/1.0 200 OK\r\nContent-Length: 5\r\n\r\nhello"
    ));
    assert!(!response_complete(
        b"HTTP/1.0 200 OK\r\nContent-Length: 5\r\n\r\nhel"
    ));
    assert!(response_complete(
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n"
    ));
    assert!(!response_complete(
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n"
    ));
    assert!(!response_complete(b"HTTP/1.0 200 OK\r\n\r\nhello"));
    assert!(!response_complete(b"garbage"));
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
        "model-2026-01-03-run-00000000-0000-0000-0000-000000000001.log",
        "model-2026-01-09.log",
        "model-2026-01-09-run-00000000-0000-0000-0000-000000000002.log",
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
    assert!(
        dir.join("model-2026-01-09-run-00000000-0000-0000-0000-000000000002.log")
            .exists()
    );
    assert!(!dir.join("metrics-2026-01-03.mlog").exists());
    assert!(!dir.join("metrics-2026-01-03.idx").exists());
    assert!(!dir.join("metrics-2026-01-03.runs").exists());
    assert!(!dir.join("model-2026-01-03.log").exists());
    assert!(
        !dir.join("model-2026-01-03-run-00000000-0000-0000-0000-000000000001.log")
            .exists()
    );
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
