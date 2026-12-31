use super::*;

#[test]
fn runtime_status_exposes_process_restart_history() {
    let status = RuntimeStatus::running("run".into(), "preset".into(), 123)
        .with_process_history(2, Some(137));

    assert_eq!(status.restart_count, 2);
    assert_eq!(status.last_exit_code, Some(137));
    let json = serde_json::to_value(status).expect("serialize runtime status");
    assert_eq!(json["restart_count"], 2);
    assert_eq!(json["last_exit_code"], 137);
}
