ALTER TABLE presets ADD COLUMN server_executable TEXT NOT NULL DEFAULT '';
ALTER TABLE presets ADD COLUMN model_path TEXT NOT NULL DEFAULT '';
ALTER TABLE presets ADD COLUMN server_settings TEXT NOT NULL DEFAULT '{"host":"127.0.0.1","port":9931,"context_size":0,"parallelism":-1,"threads":null,"gpu_layers":{"mode":"auto"}}';
ALTER TABLE presets ADD COLUMN environment_variables TEXT NOT NULL DEFAULT '[]';
ALTER TABLE presets ADD COLUMN api_defaults TEXT NOT NULL DEFAULT '{}';
