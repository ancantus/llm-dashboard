use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, SqlitePool};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub model: String,
    pub cli_params: Vec<CliParam>,
    pub environment_variables: Vec<EnvironmentVariable>,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
}

#[derive(FromRow)]
struct PresetRow {
    id: String,
    name: String,
    model: String,
    created_at_unix_ms: i64,
    updated_at_unix_ms: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PresetInput {
    pub name: String,
    pub model: String,
    #[serde(default)]
    pub cli_params: Vec<CliParam>,
    #[serde(default)]
    pub environment_variables: Vec<EnvironmentVariable>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CliParam {
    pub flag: String,
    pub value: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EnvironmentVariable {
    pub name: String,
    pub value: String,
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Preset>, sqlx::Error> {
    let rows = sqlx::query_as::<_, PresetRow>("SELECT id, name, model, created_at_unix_ms, updated_at_unix_ms FROM presets ORDER BY name COLLATE NOCASE")
        .fetch_all(pool)
        .await?;
    let mut presets = Vec::with_capacity(rows.len());
    for row in rows {
        presets.push(load(pool, row).await?);
    }
    Ok(presets)
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Preset>, sqlx::Error> {
    let row = sqlx::query_as::<_, PresetRow>(
        "SELECT id, name, model, created_at_unix_ms, updated_at_unix_ms FROM presets WHERE id = ?",
    )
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
    sqlx::query("INSERT INTO presets (id, name, model, configuration_json, created_at_unix_ms, updated_at_unix_ms) VALUES (?, ?, ?, '{}', ?, ?)")
        .bind(&id).bind(&input.name).bind(&input.model).bind(now).bind(now).execute(&mut *tx).await?;
    save_details(&mut tx, &id, &input).await?;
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
    let result =
        sqlx::query("UPDATE presets SET name = ?, model = ?, updated_at_unix_ms = ? WHERE id = ?")
            .bind(&input.name)
            .bind(&input.model)
            .bind(now_ms())
            .bind(id)
            .execute(&mut *tx)
            .await?;
    if result.rows_affected() == 0 {
        tx.rollback().await?;
        return Ok(None);
    }
    sqlx::query("DELETE FROM preset_cli_params WHERE preset_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM preset_environment_variables WHERE preset_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    save_details(&mut tx, id, &input).await?;
    tx.commit().await?;
    get(pool, id).await
}

async fn save_details(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    id: &str,
    input: &PresetInput,
) -> Result<(), sqlx::Error> {
    for param in &input.cli_params {
        sqlx::query("INSERT INTO preset_cli_params (preset_id, flag, value) VALUES (?, ?, ?)")
            .bind(id)
            .bind(&param.flag)
            .bind(param.value.as_deref())
            .execute(&mut **tx)
            .await?;
    }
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
    let cli_params = sqlx::query_as::<_, (String, Option<String>)>("SELECT flag, value FROM preset_cli_params WHERE preset_id = ? ORDER BY flag COLLATE NOCASE").bind(&row.id).fetch_all(pool).await?;
    let environment_variables = sqlx::query_as::<_, (String, String)>("SELECT name, value FROM preset_environment_variables WHERE preset_id = ? ORDER BY name COLLATE NOCASE").bind(&row.id).fetch_all(pool).await?;
    Ok(Preset {
        id: row.id,
        name: row.name,
        model: row.model,
        cli_params: cli_params
            .into_iter()
            .map(|(flag, value)| CliParam { flag, value })
            .collect(),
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
