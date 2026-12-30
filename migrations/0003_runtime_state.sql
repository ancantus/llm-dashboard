-- Runtime state persistence table
CREATE TABLE IF NOT EXISTS runtime_state (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL
);

-- Persist last running config for restart on crash and startup recovery
-- Key: 'last_config' (JSON with preset_id, run_id, config)
