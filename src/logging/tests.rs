use super::*;

#[test]
fn output_buffer_assigns_sequences_and_evicts_oldest() {
    let mut buffer = OutputBuffer::new();
    for index in 0..(OUTPUT_BUFFER_CAPACITY + 5) {
        buffer.push("run", "stdout", &format!("line {index}"), index as i64);
    }

    assert_eq!(buffer.lines.len(), OUTPUT_BUFFER_CAPACITY);
    let first = buffer.lines.front().expect("buffer keeps newest lines");
    assert_eq!(first.seq, 6);
    assert_eq!(first.text, "line 5");
    assert_eq!(first.timestamp, "1970-01-01T00:00:00.005Z");
    let last = buffer.lines.back().expect("buffer has a last line");
    assert_eq!(last.seq, (OUTPUT_BUFFER_CAPACITY + 5) as u64);
}

#[test]
fn clearing_output_keeps_sequence_numbers_monotonic() {
    let mut buffer = OutputBuffer::new();
    buffer.push("run-one", "stdout", "first", 1);
    buffer.clear();
    let next = buffer.push("run-two", "stdout", "second", 2);

    assert_eq!(next.seq, 2);
    assert_eq!(next.run_id, "run-two");
    assert_eq!(buffer.lines_after(0).len(), 1);
}

#[tokio::test]
async fn daily_and_run_logs_keep_their_expected_contents() {
    let dir = std::env::temp_dir().join(format!("llm-dashboard-logs-{}", uuid::Uuid::new_v4()));
    let first_run = uuid::Uuid::new_v4().to_string();
    let second_run = uuid::Uuid::new_v4().to_string();
    let mut log = DailyTextLog::new(dir.clone());

    log.write_line(&first_run, "stdout", "first run", 0).await;
    log.write_line(&second_run, "stderr", "second run", 1).await;

    let first =
        tokio::fs::read_to_string(dir.join(metrics::run_log_filename("1970-01-01", &first_run)))
            .await
            .expect("read first run log");
    let second =
        tokio::fs::read_to_string(dir.join(metrics::run_log_filename("1970-01-01", &second_run)))
            .await
            .expect("read second run log");
    let daily = tokio::fs::read_to_string(dir.join(metrics::model_log_filename("1970-01-01")))
        .await
        .expect("read daily log");

    assert!(first.contains("[stdout] first run"));
    assert!(!first.contains("second run"));
    assert!(second.contains("[stderr] second run"));
    assert!(daily.contains("first run"));
    assert!(daily.contains("second run"));

    tokio::fs::remove_dir_all(dir)
        .await
        .expect("remove test logs");
}
