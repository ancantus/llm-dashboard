//! Model output logging. This module owns the two places model stdout
//! and stderr lines go. `DailyTextLog` appends lines to the daily text
//! log file on disk. `OutputBuffer` keeps the most recent lines in
//! memory for the live output panel in the dashboard. The runtime
//! manager only pumps lines between the child process and this module.
//!
//! The daily text log is a plain append only file with no index yet.
//! Reading a past time range currently means scanning the file. A
//! checkpoint or skip list index can be added here later without
//! changing the pump or the dashboard.

use std::collections::VecDeque;
use std::path::PathBuf;

use serde::Serialize;
use tokio::io::AsyncWriteExt;

use crate::metrics;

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
    pub run_id: String,
    pub timestamp: String,
    pub stream: String,
    pub text: String,
}

pub(crate) struct OutputBuffer {
    lines: VecDeque<OutputLine>,
    next_seq: u64,
}

impl OutputBuffer {
    pub(crate) fn new() -> Self {
        Self {
            lines: VecDeque::new(),
            // Sequence numbers start at 1 so a client polling with
            // `after=0` receives the first line.
            next_seq: 1,
        }
    }

    pub(crate) fn push(
        &mut self,
        run_id: &str,
        stream: &str,
        text: &str,
        timestamp_ms: i64,
    ) -> OutputLine {
        let line = OutputLine {
            seq: self.next_seq,
            run_id: run_id.to_string(),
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

    pub(crate) fn clear(&mut self) {
        self.lines.clear();
    }

    /// Returns buffered lines with a sequence number above `after`,
    /// oldest first.
    pub(crate) fn lines_after(&self, after: u64) -> Vec<OutputLine> {
        self.lines
            .iter()
            .filter(|line| line.seq > after)
            .cloned()
            .collect()
    }
}

/// Appends model output to `model-<date>.log` in the log directory,
/// rotating the file when the UTC date changes and pruning old files.
pub(crate) struct DailyTextLog {
    dir: PathBuf,
    date: Option<String>,
    file: Option<tokio::fs::File>,
    run_date: Option<String>,
    run_id: Option<String>,
    run_file: Option<tokio::fs::File>,
}

impl DailyTextLog {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            date: None,
            file: None,
            run_date: None,
            run_id: None,
            run_file: None,
        }
    }

    pub(crate) async fn write_line(
        &mut self,
        run_id: &str,
        stream: &str,
        line: &str,
        timestamp_ms: i64,
    ) {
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

        if self.run_date.as_deref() != Some(today.as_str())
            || self.run_id.as_deref() != Some(run_id)
        {
            self.run_date = Some(today.clone());
            self.run_id = Some(run_id.to_string());
            self.run_file = None;
            let path = self.dir.join(metrics::run_log_filename(&today, run_id));
            match tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .await
            {
                Ok(file) => self.run_file = Some(file),
                Err(error) => {
                    eprintln!("failed to open run log {}: {error}", path.display());
                }
            }
        }

        let text = format!(
            "{} [{stream}] {line}\n",
            metrics::format_timestamp_ms(timestamp_ms)
        );
        if let Some(file) = self.file.as_mut() {
            if let Err(error) = file.write_all(text.as_bytes()).await {
                eprintln!("failed to write model log: {error}");
            } else if let Err(error) = file.flush().await {
                eprintln!("failed to flush model log: {error}");
            }
        }
        if let Some(file) = self.run_file.as_mut() {
            if let Err(error) = file.write_all(text.as_bytes()).await {
                eprintln!("failed to write run log: {error}");
            } else if let Err(error) = file.flush().await {
                eprintln!("failed to flush run log: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests;
