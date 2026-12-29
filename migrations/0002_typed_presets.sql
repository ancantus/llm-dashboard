ALTER TABLE presets ADD COLUMN server_executable TEXT NOT NULL DEFAULT '';
ALTER TABLE presets ADD COLUMN model_path TEXT NOT NULL DEFAULT '';
ALTER TABLE presets ADD COLUMN launch_arguments TEXT NOT NULL DEFAULT '[]';
ALTER TABLE presets ADD COLUMN environment_variables TEXT NOT NULL DEFAULT '[]';
ALTER TABLE presets ADD COLUMN api_defaults TEXT NOT NULL DEFAULT '{}';
