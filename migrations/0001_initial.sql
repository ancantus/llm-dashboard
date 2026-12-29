CREATE TABLE presets (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    configuration_json TEXT NOT NULL,
    created_at_unix_ms INTEGER NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE runs (
    id TEXT PRIMARY KEY NOT NULL,
    preset_id TEXT NOT NULL,
    preset_snapshot_json TEXT NOT NULL,
    state TEXT NOT NULL,
    started_at_unix_ms INTEGER NOT NULL,
    ended_at_unix_ms INTEGER,
    exit_code INTEGER,
    status_message TEXT
);

CREATE INDEX runs_started_at ON runs (started_at_unix_ms);

CREATE TABLE metric_samples (
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    metric_name TEXT NOT NULL,
    sampled_at_unix_ms INTEGER NOT NULL,
    sample_kind TEXT NOT NULL,
    value REAL,
    availability TEXT NOT NULL,
    PRIMARY KEY (run_id, metric_name, sampled_at_unix_ms)
);

CREATE INDEX metric_samples_time ON metric_samples (run_id, sampled_at_unix_ms);

CREATE TABLE derived_measurements (
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    measurement_name TEXT NOT NULL,
    sampled_at_unix_ms INTEGER NOT NULL,
    value REAL,
    availability TEXT NOT NULL,
    PRIMARY KEY (run_id, measurement_name, sampled_at_unix_ms)
);

CREATE TABLE telemetry_samples (
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    measurement_name TEXT NOT NULL,
    sampled_at_unix_ms INTEGER NOT NULL,
    value REAL,
    availability TEXT NOT NULL,
    PRIMARY KEY (run_id, measurement_name, sampled_at_unix_ms)
);

CREATE INDEX telemetry_samples_time ON telemetry_samples (run_id, sampled_at_unix_ms);
