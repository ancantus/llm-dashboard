use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, SqlitePool};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub server_executable: String,
    pub model_path: String,
    pub server_settings: ServerSettings,
    pub environment_variables: Vec<EnvironmentVariable>,
    pub api_defaults: ApiDefaults,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
}

#[derive(FromRow)]
struct PresetRow {
    id: String,
    name: String,
    server_executable: String,
    model_path: String,
    created_at_unix_ms: i64,
    updated_at_unix_ms: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PresetInput {
    pub name: String,
    pub server_executable: String,
    pub model_path: String,
    pub server_settings: ServerSettings,
    pub environment_variables: Vec<EnvironmentVariable>,
    pub api_defaults: ApiDefaults,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EnvironmentVariable {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ApiDefaults {
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: u32,
    pub max_tokens: i32,
    pub repeat_penalty: f32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ServerSettings {
    pub host: String,
    pub port: u16,
    pub context_size: u32,
    pub parallelism: i32,
    pub threads: Option<u32>,
    pub gpu_layers: GpuLayers,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "mode", content = "count", rename_all = "snake_case")]
#[derive(PartialEq)]
pub enum GpuLayers {
    Auto,
    All,
    Count(u32),
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Preset>, sqlx::Error> {
    let rows = sqlx::query_as::<_, PresetRow>("SELECT id, name, server_executable, model_path, created_at_unix_ms, updated_at_unix_ms FROM presets ORDER BY name COLLATE NOCASE")
        .fetch_all(pool)
        .await?;
    let mut presets = Vec::with_capacity(rows.len());
    for row in rows {
        presets.push(load(pool, row).await?);
    }
    Ok(presets)
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Preset>, sqlx::Error> {
    let row = sqlx::query_as::<_, PresetRow>("SELECT id, name, server_executable, model_path, created_at_unix_ms, updated_at_unix_ms FROM presets WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    match row {
        Some(row) => load(pool, row).await.map(Some),
        None => Ok(None),
    }
}

pub async fn create(pool: &SqlitePool, input: PresetInput) -> Result<Preset, sqlx::Error> {
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_ms();
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO presets (id, name, server_executable, model_path, configuration_json, created_at_unix_ms, updated_at_unix_ms) VALUES (?, ?, ?, ?, '{}', ?, ?)")
        .bind(&id).bind(&input.name).bind(&input.server_executable).bind(&input.model_path).bind(now).bind(now).execute(&mut *tx).await?;
    save_settings(&mut tx, &id, &input).await?;
    tx.commit().await?;
    get(pool, &id)
        .await
        .map(|preset| preset.expect("inserted preset exists"))
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    input: PresetInput,
) -> Result<Option<Preset>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let result = sqlx::query("UPDATE presets SET name = ?, server_executable = ?, model_path = ?, updated_at_unix_ms = ? WHERE id = ?")
        .bind(&input.name).bind(&input.server_executable).bind(&input.model_path)
        .bind(now_ms()).bind(id).execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        tx.rollback().await?;
        return Ok(None);
    }
    sqlx::query("DELETE FROM preset_environment_variables WHERE preset_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM preset_server_settings WHERE preset_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM preset_api_defaults WHERE preset_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    save_settings(&mut tx, id, &input).await?;
    tx.commit().await?;
    get(pool, id).await
}

async fn save_settings(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    id: &str,
    input: &PresetInput,
) -> Result<(), sqlx::Error> {
    let settings = &input.server_settings;
    let (mode, count) = match settings.gpu_layers {
        GpuLayers::Auto => ("auto", None),
        GpuLayers::All => ("all", None),
        GpuLayers::Count(count) => ("count", Some(count)),
    };
    sqlx::query("INSERT INTO preset_server_settings (preset_id, host, port, context_size, parallelism, threads, gpu_layers_mode, gpu_layers_count) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(id).bind(&settings.host).bind(settings.port).bind(settings.context_size).bind(settings.parallelism).bind(settings.threads).bind(mode).bind(count).execute(&mut **tx).await?;
    let defaults = &input.api_defaults;
    sqlx::query("INSERT INTO preset_api_defaults (preset_id, temperature, top_p, top_k, max_tokens, repeat_penalty) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(id).bind(defaults.temperature).bind(defaults.top_p).bind(defaults.top_k).bind(defaults.max_tokens).bind(defaults.repeat_penalty).execute(&mut **tx).await?;
    for variable in &input.environment_variables {
        sqlx::query(
            "INSERT INTO preset_environment_variables (preset_id, name, value) VALUES (?, ?, ?)",
        )
        .bind(id)
        .bind(&variable.name)
        .bind(&variable.value)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn load(pool: &SqlitePool, row: PresetRow) -> Result<Preset, sqlx::Error> {
    let settings = sqlx::query_as::<_, (String, i64, i64, i64, Option<i64>, String, Option<i64>)>("SELECT host, port, context_size, parallelism, threads, gpu_layers_mode, gpu_layers_count FROM preset_server_settings WHERE preset_id = ?").bind(&row.id).fetch_optional(pool).await?;
    let defaults = sqlx::query_as::<_, (f64, f64, i64, i64, f64)>("SELECT temperature, top_p, top_k, max_tokens, repeat_penalty FROM preset_api_defaults WHERE preset_id = ?").bind(&row.id).fetch_optional(pool).await?;
    let environment_variables = sqlx::query_as::<_, (String, String)>("SELECT name, value FROM preset_environment_variables WHERE preset_id = ? ORDER BY name COLLATE NOCASE").bind(&row.id).fetch_all(pool).await?;
    let (host, port, context_size, parallelism, threads, mode, count) =
        settings.unwrap_or(("127.0.0.1".into(), 9931, 0, -1, None, "auto".into(), None));
    let gpu_layers = match mode.as_str() {
        "all" => GpuLayers::All,
        "count" => GpuLayers::Count(count.unwrap_or(0) as u32),
        _ => GpuLayers::Auto,
    };
    let (temperature, top_p, top_k, max_tokens, repeat_penalty) =
        defaults.unwrap_or((0.8, 0.95, 40, -1, 1.1));
    Ok(Preset {
        id: row.id,
        name: row.name,
        server_executable: row.server_executable,
        model_path: row.model_path,
        server_settings: ServerSettings {
            host,
            port: port as u16,
            context_size: context_size as u32,
            parallelism: parallelism as i32,
            threads: threads.map(|n| n as u32),
            gpu_layers,
        },
        api_defaults: ApiDefaults {
            temperature: temperature as f32,
            top_p: top_p as f32,
            top_k: top_k as u32,
            max_tokens: max_tokens as i32,
            repeat_penalty: repeat_penalty as f32,
        },
        environment_variables: environment_variables
            .into_iter()
            .map(|(name, value)| EnvironmentVariable { name, value })
            .collect(),
        created_at_unix_ms: row.created_at_unix_ms,
        updated_at_unix_ms: row.updated_at_unix_ms,
    })
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM presets WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
