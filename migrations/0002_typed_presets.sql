ALTER TABLE presets ADD COLUMN server_executable TEXT NOT NULL DEFAULT '';
ALTER TABLE presets ADD COLUMN model_path TEXT NOT NULL DEFAULT '';

CREATE TABLE preset_server_settings (
    preset_id TEXT PRIMARY KEY NOT NULL REFERENCES presets(id) ON DELETE CASCADE,
    host TEXT NOT NULL,
    port INTEGER NOT NULL,
    context_size INTEGER NOT NULL,
    parallelism INTEGER NOT NULL,
    threads INTEGER,
    gpu_layers_mode TEXT NOT NULL,
    gpu_layers_count INTEGER
);

CREATE TABLE preset_api_defaults (
    preset_id TEXT PRIMARY KEY NOT NULL REFERENCES presets(id) ON DELETE CASCADE,
    temperature REAL NOT NULL,
    top_p REAL NOT NULL,
    top_k INTEGER NOT NULL,
    max_tokens INTEGER NOT NULL,
    repeat_penalty REAL NOT NULL
);

CREATE TABLE preset_environment_variables (
    preset_id TEXT NOT NULL REFERENCES presets(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (preset_id, name)
);
