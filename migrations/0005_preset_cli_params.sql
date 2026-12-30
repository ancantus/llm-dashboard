CREATE TABLE preset_cli_params (
    preset_id TEXT NOT NULL REFERENCES presets(id) ON DELETE CASCADE,
    flag TEXT NOT NULL,
    value TEXT,
    PRIMARY KEY (preset_id, flag)
);

-- Preserve non-default typed settings as explicit CLI parameters.
INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--ctx-size', CAST(context_size AS TEXT)
FROM preset_server_settings WHERE context_size > 0;

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--parallel', CAST(parallelism AS TEXT)
FROM preset_server_settings WHERE parallelism >= 0;

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--threads', CAST(threads AS TEXT)
FROM preset_server_settings WHERE threads IS NOT NULL;

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--gpu-layers', '-1'
FROM preset_server_settings WHERE gpu_layers_mode = 'all';

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--gpu-layers', CAST(gpu_layers_count AS TEXT)
FROM preset_server_settings WHERE gpu_layers_mode = 'count' AND gpu_layers_count IS NOT NULL;

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--temp', CAST(temperature AS TEXT)
FROM preset_api_defaults WHERE ABS(temperature - 0.8) > 0.0001;

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--top-k', CAST(top_k AS TEXT)
FROM preset_api_defaults WHERE top_k != 40;

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--top-p', CAST(top_p AS TEXT)
FROM preset_api_defaults WHERE ABS(top_p - 0.95) > 0.0001;

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--repeat-penalty', CAST(repeat_penalty AS TEXT)
FROM preset_api_defaults WHERE ABS(repeat_penalty - 1.0) > 0.0001;

INSERT INTO preset_cli_params (preset_id, flag, value)
SELECT preset_id, '--predict', CAST(max_tokens AS TEXT)
FROM preset_api_defaults WHERE max_tokens != -1;

DROP TABLE preset_server_settings;
DROP TABLE preset_api_defaults;

ALTER TABLE presets DROP COLUMN cache_dir;
