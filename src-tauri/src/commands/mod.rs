//! Tauri command handlers for database, AI, and search operations

pub mod ai_commands;
pub mod search_commands;

use crate::database::{
    models::*, 
    operations::{EntryOps, TagOps, EmbeddingOps, MetadataOps},
    DatabasePool
};
use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::State;

pub use ai_commands::*;
pub use search_commands::*;

/// Get database pool from app state
type DbPool = Arc<Mutex<DatabasePool>>;

/// Entry management commands
#[tauri::command]
pub async fn create_entry(
    pool: State<'_, DbPool>,
    new_entry: NewEntry,
) -> Result<Entry, String> {
    let pool = pool.lock().await;
    EntryOps::create(&*pool, new_entry)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_entry(
    pool: State<'_, DbPool>,
    id: String,
) -> Result<Option<Entry>, String> {
    let pool = pool.lock().await;
    EntryOps::get_by_id(&*pool, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_entries(
    pool: State<'_, DbPool>,
    limit: i32,
    offset: i32,
    include_archived: bool,
) -> Result<Vec<Entry>, String> {
    let pool = pool.lock().await;
    EntryOps::list(&*pool, limit, offset, include_archived)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_entry(
    pool: State<'_, DbPool>,
    id: String,
    title: Option<String>,
    content_path: Option<String>,
    content_hash: Option<String>,
    word_count: Option<i32>,
    character_count: Option<i32>,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    EntryOps::update(
        &*pool,
        &id,
        title,
        content_path,
        content_hash,
        word_count,
        character_count,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_entry(
    pool: State<'_, DbPool>,
    id: String,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    EntryOps::delete(&*pool, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_entries(
    pool: State<'_, DbPool>,
    query: String,
    limit: i32,
    offset: i32,
) -> Result<Vec<Entry>, String> {
    let pool = pool.lock().await;
    EntryOps::search(&*pool, &query, limit, offset)
        .await
        .map_err(|e| e.to_string())
}

/// Tag management commands
#[tauri::command]
pub async fn create_tag(
    pool: State<'_, DbPool>,
    new_tag: NewTag,
) -> Result<Tag, String> {
    let pool = pool.lock().await;
    TagOps::create(&*pool, new_tag)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_tags(
    pool: State<'_, DbPool>,
) -> Result<Vec<Tag>, String> {
    let pool = pool.lock().await;
    TagOps::list(&*pool)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_tag_to_entry(
    pool: State<'_, DbPool>,
    entry_id: String,
    tag_id: String,
) -> Result<(), String> {
    let pool = pool.lock().await;
    TagOps::add_to_entry(&*pool, &entry_id, &tag_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_entry_tags(
    pool: State<'_, DbPool>,
    entry_id: String,
) -> Result<Vec<Tag>, String> {
    let pool = pool.lock().await;
    TagOps::get_for_entry(&*pool, &entry_id)
        .await
        .map_err(|e| e.to_string())
}

/// Database health check
#[tauri::command]
pub async fn database_health_check(
    pool: State<'_, DbPool>,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    crate::database::health_check(&*pool)
        .await
        .map_err(|e| e.to_string())
}