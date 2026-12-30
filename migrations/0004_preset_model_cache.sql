ALTER TABLE presets ADD COLUMN model TEXT NOT NULL DEFAULT '';
ALTER TABLE presets ADD COLUMN cache_dir TEXT NOT NULL DEFAULT '';

UPDATE presets SET model = model_path WHERE model_path != '';

ALTER TABLE presets DROP COLUMN server_executable;
ALTER TABLE presets DROP COLUMN model_path;
