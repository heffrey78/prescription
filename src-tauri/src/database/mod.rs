//! Database module for Prescription
//! 
//! Provides SQLite database integration with vector search capabilities
//! for storing entries, metadata, and embeddings.

pub mod schema;
pub mod models;
pub mod operations;
pub mod autosave;
pub mod integrity;
pub mod indexing;

use sqlx::{sqlite::SqlitePoolOptions, SqlitePool, Row};
use std::path::Path;
use chrono::{DateTime, Utc};

/// Database connection pool
pub type DatabasePool = SqlitePool;

/// Initialize database connection pool
pub async fn initialize_database(database_path: &Path) -> Result<DatabasePool, sqlx::Error> {
    log::info!("Initializing database at: {}", database_path.display());
    
    // Ensure parent directory exists
    if let Some(parent) = database_path.parent() {
        log::info!("Creating parent directory: {}", parent.display());
        std::fs::create_dir_all(parent).map_err(|e| {
            log::error!("Failed to create parent directory {}: {}", parent.display(), e);
            sqlx::Error::Io(e)
        })?;
    }

    // Check if database file is writable location
    if let Some(parent) = database_path.parent() {
        let test_file = parent.join(".test_write");
        if let Err(e) = std::fs::write(&test_file, b"test") {
            log::error!("Cannot write to database directory {}: {}", parent.display(), e);
            return Err(sqlx::Error::Io(e));
        }
        let _ = std::fs::remove_file(&test_file);
        log::info!("Directory write test successful");
    }

    // Try to create an empty database file if it doesn't exist
    if !database_path.exists() {
        if let Err(e) = std::fs::File::create(database_path) {
            log::error!("Cannot create database file {}: {}", database_path.display(), e);
            return Err(sqlx::Error::Io(e));
        }
        log::info!("Created empty database file");
    }

    // Create connection pool - use simple sqlite: format
    let database_url = format!("sqlite:{}", database_path.display());
    log::info!("Connecting to database URL: {}", database_url);
    let pool = SqlitePoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .map_err(|e| {
            log::error!("Failed to connect to database {}: {}", database_url, e);
            // Try alternative connection string format
            log::info!("Trying alternative connection format");
            e
        })?;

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

    // Initialize auto-save manager
    let pool_arc = std::sync::Arc::new(pool.clone());
    autosave::initialize_autosave(pool_arc).await?;

    // Run integrity check on startup
    match integrity::initialize_integrity_checking(&pool).await {
        Ok(result) => {
            if result.has_corruption {
                log::warn!("Database corruption detected and repair attempted");
                if !result.repair_actions_taken.is_empty() {
                    log::info!("Repair actions taken: {:?}", result.repair_actions_taken);
                }
                if result.backup_created.is_some() {
                    log::info!("Backup created at: {:?}", result.backup_created);
                }
            } else {
                log::info!("Database integrity check passed");
            }
        }
        Err(e) => {
            log::error!("Integrity check failed: {}", e);
            // Continue anyway - integrity check failure shouldn't prevent startup
        }
    }

    // Initialize search performance indexing
    match indexing::initialize_indexing(&pool).await {
        Ok(_) => {
            log::info!("Search indexing optimization completed");
        }
        Err(e) => {
            log::error!("Indexing initialization failed: {}", e);
            // Continue anyway - indexing failure shouldn't prevent startup
        }
    }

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
    log::info!("Applying initial schema migration...");
    apply_migration(pool, "001_initial_schema", schema::INITIAL_SCHEMA).await.map_err(|e| {
        log::error!("Initial schema migration failed: {}", e);
        e
    })?;
    
    // Apply favorite column migration
    apply_migration(pool, "002_add_favorite_column", schema::ADD_FAVORITE_COLUMN).await?;
    
    // Apply folder support migration
    apply_migration(pool, "003_add_folder_support", schema::ADD_FOLDER_SUPPORT).await?;
    
    // Apply folder_id column migration (separate to handle potential errors gracefully)
    apply_migration_safely(pool, "004_add_folder_id_column", schema::ADD_FOLDER_ID_COLUMN).await?;
    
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
        // Execute migration SQL statement by statement
        // Handle complex statements like triggers that contain semicolons
        let statements = split_sql_statements(sql);
            
        for statement in statements {
            log::info!("Executing SQL: {}", statement);
            sqlx::query(&statement).execute(pool).await.map_err(|e| {
                log::error!("Failed to execute SQL statement: {}", statement);
                log::error!("Error: {}", e);
                e
            })?;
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

/// Apply migration safely, ignoring errors if column/table already exists
async fn apply_migration_safely(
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
        // Execute migration SQL statement by statement, ignoring certain expected errors
        let statements = split_sql_statements(sql);
            
        for statement in statements {
            log::debug!("Executing safe SQL: {}", statement);
            match sqlx::query(&statement).execute(pool).await {
                Ok(_) => {},
                Err(e) => {
                    let error_msg = e.to_string().to_lowercase();
                    // Ignore "column already exists" or "table already exists" errors
                    if error_msg.contains("duplicate column name") 
                        || error_msg.contains("already exists")
                        || error_msg.contains("column name already exists") {
                        log::info!("Ignoring expected migration error: {}", e);
                    } else {
                        log::error!("Migration error in statement '{}': {}", statement, e);
                        return Err(e);
                    }
                }
            }
        }

        // Record migration
        sqlx::query("INSERT INTO migrations (version) VALUES (?)")
            .bind(version)
            .execute(pool)
            .await?;

        log::info!("Applied safe migration: {}", version);
    }

    Ok(())
}

/// Split SQL statements intelligently, handling triggers and other complex blocks
fn split_sql_statements(sql: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut current_statement = String::new();
    let mut in_trigger = false;
    let mut brace_count = 0;
    
    for line in sql.lines() {
        let line = line.trim();
        
        // Skip empty lines and pure comments
        if line.is_empty() || line.starts_with("--") {
            if !current_statement.is_empty() {
                current_statement.push('\n');
                current_statement.push_str(line);
            }
            continue;
        }
        
        current_statement.push('\n');
        current_statement.push_str(line);
        
        // Track if we're inside a trigger
        if line.to_uppercase().contains("CREATE TRIGGER") {
            in_trigger = true;
        }
        
        // Count BEGIN/END blocks
        if line.to_uppercase().contains("BEGIN") {
            brace_count += 1;
        }
        if line.to_uppercase().contains("END") {
            brace_count -= 1;
        }
        
        // If we hit a semicolon and we're not in a trigger block, end the statement
        if line.ends_with(';') {
            if !in_trigger || (in_trigger && brace_count == 0 && line.to_uppercase().contains("END")) {
                statements.push(current_statement.trim().to_string());
                current_statement.clear();
                in_trigger = false;
                brace_count = 0;
            }
        }
    }
    
    // Add any remaining statement
    if !current_statement.trim().is_empty() {
        statements.push(current_statement.trim().to_string());
    }
    
    statements.into_iter().filter(|s| !s.is_empty()).collect()
}

/// Check database health
pub async fn health_check(pool: &DatabasePool) -> Result<bool, sqlx::Error> {
    let result: i64 = sqlx::query_scalar("SELECT 1")
        .fetch_one(pool)
        .await?;
    
    Ok(result == 1)
}