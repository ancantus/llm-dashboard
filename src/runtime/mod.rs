use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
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
}
