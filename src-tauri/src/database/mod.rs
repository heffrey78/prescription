//! Database module for Prescription
//! 
//! Provides SQLite database integration with vector search capabilities
//! for storing entries, metadata, and embeddings.

pub mod schema;
pub mod models;
pub mod operations;

use sqlx::{sqlite::SqlitePoolOptions, SqlitePool, Row};
use std::path::Path;
use chrono::{DateTime, Utc};

/// Database connection pool
pub type DatabasePool = SqlitePool;

/// Initialize database connection pool
pub async fn initialize_database(database_path: &Path) -> Result<DatabasePool, sqlx::Error> {
    // Ensure parent directory exists
    if let Some(parent) = database_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| sqlx::Error::Io(e))?;
    }

    // Create connection pool
    let database_url = format!("sqlite:{}", database_path.display());
    let pool = SqlitePoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    // Enable WAL mode for better concurrent access
    sqlx::query("PRAGMA journal_mode = WAL")
        .execute(&pool)
        .await?;
    
    // Enable foreign keys
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await?;

    // Run migrations
    run_migrations(&pool).await?;

    Ok(pool)
}

/// Run database migrations
async fn run_migrations(pool: &DatabasePool) -> Result<(), sqlx::Error> {
    // Create migrations table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS migrations (
            id INTEGER PRIMARY KEY,
            version TEXT NOT NULL UNIQUE,
            applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Apply initial schema migration
    apply_migration(pool, "001_initial_schema", schema::INITIAL_SCHEMA).await?;
    
    Ok(())
}

/// Apply a single migration
async fn apply_migration(
    pool: &DatabasePool,
    version: &str,
    sql: &str,
) -> Result<(), sqlx::Error> {
    // Check if migration already applied
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM migrations WHERE version = ?)"
    )
    .bind(version)
    .fetch_one(pool)
    .await?;

    if !exists {
        // Execute migration SQL
        for statement in sql.split(';').filter(|s| !s.trim().is_empty()) {
            sqlx::query(statement).execute(pool).await?;
        }

        // Record migration
        sqlx::query("INSERT INTO migrations (version) VALUES (?)")
            .bind(version)
            .execute(pool)
            .await?;

        log::info!("Applied migration: {}", version);
    }

    Ok(())
}

/// Check database health
pub async fn health_check(pool: &DatabasePool) -> Result<bool, sqlx::Error> {
    let result: i64 = sqlx::query_scalar("SELECT 1")
        .fetch_one(pool)
        .await?;
    
    Ok(result == 1)
}