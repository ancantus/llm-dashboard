use std::{io, path::PathBuf, time::Duration};

pub use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;

pub mod presets;

use crate::config::executable_directory;

const DATABASE_FILENAME: &str = "llm-dashboard.sqlite3";

pub fn database_path() -> io::Result<PathBuf> {
    Ok(executable_directory()?.join(DATABASE_FILENAME))
}

pub async fn connect(path: PathBuf) -> Result<SqlitePool, sqlx::Error> {
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}
