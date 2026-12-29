use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

#[derive(Clone, Debug, Deserialize, Serialize, FromRow)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub server_executable: String,
    pub model_path: String,
    pub launch_arguments: String,
    pub environment_variables: String,
    pub api_defaults: String,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PresetInput {
    pub name: String,
    pub server_executable: String,
    pub model_path: String,
    pub launch_arguments: Vec<String>,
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
    pub host: String,
    pub port: u16,
    pub context_size: u32,
    pub parallelism: u32,
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Preset>, sqlx::Error> {
    sqlx::query_as::<_, Preset>("SELECT * FROM presets ORDER BY name COLLATE NOCASE")
        .fetch_all(pool)
        .await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Preset>, sqlx::Error> {
    sqlx::query_as::<_, Preset>("SELECT * FROM presets WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn create(pool: &SqlitePool, input: PresetInput) -> Result<Preset, sqlx::Error> {
    let id = new_id();
    let now = now_ms();
    sqlx::query("INSERT INTO presets (id, name, server_executable, model_path, launch_arguments, environment_variables, api_defaults, created_at_unix_ms, updated_at_unix_ms) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&id).bind(&input.name).bind(&input.server_executable).bind(&input.model_path)
        .bind(serde_json::to_string(&input.launch_arguments).expect("serializing strings cannot fail"))
        .bind(serde_json::to_string(&input.environment_variables).expect("serializing strings cannot fail"))
        .bind(serde_json::to_string(&input.api_defaults).expect("serializing defaults cannot fail"))
        .bind(now).bind(now).execute(pool).await?;
    get(pool, &id)
        .await
        .map(|preset| preset.expect("inserted preset exists"))
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    input: PresetInput,
) -> Result<Option<Preset>, sqlx::Error> {
    let result = sqlx::query("UPDATE presets SET name = ?, server_executable = ?, model_path = ?, launch_arguments = ?, environment_variables = ?, api_defaults = ?, updated_at_unix_ms = ? WHERE id = ?")
        .bind(&input.name).bind(&input.server_executable).bind(&input.model_path)
        .bind(serde_json::to_string(&input.launch_arguments).expect("serializing strings cannot fail"))
        .bind(serde_json::to_string(&input.environment_variables).expect("serializing strings cannot fail"))
        .bind(serde_json::to_string(&input.api_defaults).expect("serializing defaults cannot fail"))
        .bind(now_ms()).bind(id).execute(pool).await?;
    if result.rows_affected() == 0 {
        return Ok(None);
    }
    get(pool, id).await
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

fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "preset-{}-{}",
        now_ms(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}
