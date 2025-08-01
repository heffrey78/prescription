//! Tauri command handlers for database, AI, and search operations

pub mod ai_commands;
pub mod search_commands;
pub mod platform;
pub mod privacy_commands;

use crate::database::{
    models::*, 
    operations::{EntryOps, TagOps, EmbeddingOps, MetadataOps, FolderOps, FolderWithChildren},
    autosave::{schedule_autosave, flush_all_saves},
    integrity::{periodic_integrity_check, IntegrityChecker, IntegrityCheckResult},
    indexing::{get_indexing_report, IndexingManager, PerformanceReport, QueryPlan},
    DatabasePool
};
use crate::privacy::{record_local_operation, DataOperation};
use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::State;
use std::path::PathBuf;
use tokio::fs;

pub use ai_commands::*;
pub use search_commands::*;
pub use platform::*;
pub use privacy_commands::*;

/// Get database pool from app state
type DbPool = Arc<Mutex<DatabasePool>>;

/// Entry management commands
#[tauri::command]
pub async fn create_entry(
    pool: State<'_, DbPool>,
    new_entry: NewEntry,
    content: Option<String>,
) -> Result<Entry, String> {
    let start_time = std::time::Instant::now();
    
    // Write content to file if provided
    if let Some(content_val) = &content {
        if let Err(e) = write_entry_content(new_entry.content_path.clone(), content_val.clone()).await {
            return Err(format!("Failed to write content: {}", e));
        }
    }
    
    let pool = pool.lock().await;
    let result = EntryOps::create(&*pool, new_entry)
        .await
        .map_err(|e| e.to_string());
    
    // Record privacy operation
    let duration = start_time.elapsed().as_millis() as u64;
    let _ = record_local_operation(
        DataOperation::EntryWrite,
        "Created new entry in local database".to_string(),
        None,
        Some(duration),
    ).await;
    
    result
}

#[tauri::command]
pub async fn get_entry(
    pool: State<'_, DbPool>,
    id: String,
) -> Result<Option<Entry>, String> {
    let start_time = std::time::Instant::now();
    let pool = pool.lock().await;
    
    let result = EntryOps::get_by_id(&*pool, &id)
        .await
        .map_err(|e| e.to_string());
    
    // Record privacy operation
    let duration = start_time.elapsed().as_millis() as u64;
    let _ = record_local_operation(
        DataOperation::EntryRead,
        "Retrieved entry from local database".to_string(),
        None,
        Some(duration),
    ).await;
    
    result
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
    content: Option<String>,
    content_hash: Option<String>,
    folder_id: Option<Option<String>>,
    word_count: Option<i32>,
    character_count: Option<i32>,
) -> Result<bool, String> {
    // If content is provided and we have a content path, write the content to file
    if let (Some(content_val), Some(path)) = (&content, &content_path) {
        if let Err(e) = write_entry_content(path.clone(), content_val.clone()).await {
            return Err(format!("Failed to write content: {}", e));
        }
    }
    
    let pool = pool.lock().await;
    EntryOps::update(
        &*pool,
        &id,
        title,
        content_path,
        content_hash,
        folder_id,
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
    let start_time = std::time::Instant::now();
    let pool = pool.lock().await;
    
    let result = EntryOps::search(&*pool, &query, limit, offset)
        .await
        .map_err(|e| e.to_string());
    
    // Record privacy operation
    let duration = start_time.elapsed().as_millis() as u64;
    let _ = record_local_operation(
        DataOperation::Search,
        format!("Local database search: '{}'", query),
        Some(query.len() as u64),
        Some(duration),
    ).await;
    
    result
}

#[tauri::command]
pub async fn get_recent_entries(
    pool: State<'_, DbPool>,
    limit: i32,
) -> Result<Vec<Entry>, String> {
    let pool = pool.lock().await;
    EntryOps::list(&*pool, limit, 0, false) // Get recent entries, no archived
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_entries_content(
    pool: State<'_, DbPool>,
    entry_ids: Vec<String>,
) -> Result<Vec<(String, String)>, String> {
    let pool = pool.lock().await;
    let mut results = Vec::new();
    
    for id in entry_ids {
        if let Ok(Some(entry)) = EntryOps::get_by_id(&*pool, &id).await {
            // For now, we'll use the title as content since content is stored as path
            // In a real implementation, you'd read the content from the file path
            results.push((id, entry.title));
        }
    }
    
    Ok(results)
}

/// Content file operations
#[tauri::command]
pub async fn read_entry_content(
    content_path: String,
) -> Result<String, String> {
    let start_time = std::time::Instant::now();
    
    if content_path.is_empty() {
        return Ok(String::new());
    }
    
    // Ensure content path is relative and safe
    let safe_path = if content_path.starts_with('/') || content_path.contains("..") {
        return Err("Invalid content path".to_string());
    } else {
        PathBuf::from("data").join(&content_path)
    };
    
    let result = match fs::read_to_string(&safe_path).await {
        Ok(content) => Ok(content),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Create file with basic template if it doesn't exist
            Ok(String::new())
        },
        Err(e) => Err(format!("Failed to read content: {}", e))
    };
    
    // Record privacy operation
    let duration = start_time.elapsed().as_millis() as u64;
    let _ = record_local_operation(
        DataOperation::EntryRead,
        format!("Read entry content from {}", content_path),
        None,
        Some(duration),
    ).await;
    
    result
}

#[tauri::command]
pub async fn write_entry_content(
    content_path: String,
    content: String,
) -> Result<(), String> {
    let start_time = std::time::Instant::now();
    
    if content_path.is_empty() {
        return Err("Content path cannot be empty".to_string());
    }
    
    // Ensure content path is relative and safe
    let safe_path = if content_path.starts_with('/') || content_path.contains("..") {
        return Err("Invalid content path".to_string());
    } else {
        PathBuf::from("data").join(&content_path)
    };
    
    // Create directory if it doesn't exist
    if let Some(parent) = safe_path.parent() {
        if let Err(e) = fs::create_dir_all(parent).await {
            return Err(format!("Failed to create directory: {}", e));
        }
    }
    
    let result = fs::write(&safe_path, content.as_bytes())
        .await
        .map_err(|e| format!("Failed to write content: {}", e));
    
    // Record privacy operation
    let duration = start_time.elapsed().as_millis() as u64;
    let _ = record_local_operation(
        DataOperation::EntryWrite,
        format!("Wrote entry content to {}", content_path),
        Some(content.len() as u64),
        Some(duration),
    ).await;
    
    result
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

/// Auto-save commands
#[tauri::command]
pub async fn schedule_entry_autosave(
    entry_id: String,
    title: Option<String>,
    content: Option<String>,
    content_hash: Option<String>,
    word_count: Option<i32>,
    character_count: Option<i32>,
) -> Result<(), String> {
    schedule_autosave(entry_id, title, content, content_hash, word_count, character_count)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn flush_pending_saves() -> Result<Vec<String>, String> {
    flush_all_saves()
        .await
        .map_err(|e| e.to_string())
}

/// Database integrity commands
#[tauri::command]
pub async fn check_database_integrity(
    pool: State<'_, DbPool>,
) -> Result<IntegrityCheckResult, String> {
    let pool = pool.lock().await;
    let checker = IntegrityChecker::new(pool.clone());
    checker.startup_check()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn quick_integrity_check(
    pool: State<'_, DbPool>,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    periodic_integrity_check(&*pool)
        .await
        .map_err(|e| e.to_string())
}

/// Search performance and indexing commands
#[tauri::command]
pub async fn get_database_performance_report(
    pool: State<'_, DbPool>,
) -> Result<PerformanceReport, String> {
    let pool = pool.lock().await;
    get_indexing_report(&*pool)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn analyze_query_performance(
    pool: State<'_, DbPool>,
    query: String,
) -> Result<QueryPlan, String> {
    let pool = pool.lock().await;
    let indexing_manager = IndexingManager::new(pool.clone());
    indexing_manager.analyze_query(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn optimize_database_indexes(
    pool: State<'_, DbPool>,
) -> Result<String, String> {
    let pool = pool.lock().await;
    let indexing_manager = IndexingManager::new(pool.clone());
    
    // Get recommendations
    let recommendations = indexing_manager.get_recommendations()
        .await
        .map_err(|e| e.to_string())?;
    
    let mut applied_count = 0;
    let mut errors = Vec::new();
    
    // Apply high and critical priority recommendations
    for rec in recommendations {
        if matches!(rec.priority, crate::database::indexing::IndexPriority::High | crate::database::indexing::IndexPriority::Critical) {
            match indexing_manager.apply_recommendation(&rec).await {
                Ok(true) => applied_count += 1,
                Ok(false) => {},
                Err(e) => errors.push(format!("Failed to apply {}: {}", rec.index_name, e)),
            }
        }
    }
    
    // Update statistics
    indexing_manager.update_statistics()
        .await
        .map_err(|e| e.to_string())?;
    
    if errors.is_empty() {
        Ok(format!("Applied {} index optimizations successfully", applied_count))
    } else {
        Ok(format!("Applied {} optimizations with {} errors: {}", applied_count, errors.len(), errors.join(", ")))
    }
}

/// Folder management commands
#[tauri::command]
pub async fn create_folder(
    pool: State<'_, DbPool>,
    new_folder: NewFolder,
) -> Result<Folder, String> {
    let pool = pool.lock().await;
    FolderOps::create(&*pool, new_folder)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_folder(
    pool: State<'_, DbPool>,
    id: String,
) -> Result<Option<Folder>, String> {
    let pool = pool.lock().await;
    FolderOps::get_by_id(&*pool, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_folders(
    pool: State<'_, DbPool>,
) -> Result<Vec<Folder>, String> {
    let pool = pool.lock().await;
    FolderOps::list(&*pool)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_folder_tree(
    pool: State<'_, DbPool>,
) -> Result<Vec<FolderWithChildren>, String> {
    let pool = pool.lock().await;
    FolderOps::get_tree(&*pool)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_folder(
    pool: State<'_, DbPool>,
    id: String,
    name: Option<String>,
    parent_id: Option<Option<String>>,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    FolderOps::update(&*pool, &id, name, parent_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_folder(
    pool: State<'_, DbPool>,
    id: String,
    move_entries_to: Option<String>,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    FolderOps::delete(&*pool, &id, move_entries_to.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_folder_entries(
    pool: State<'_, DbPool>,
    folder_id: Option<String>,
    limit: i32,
    offset: i32,
    include_archived: bool,
) -> Result<Vec<Entry>, String> {
    let pool = pool.lock().await;
    FolderOps::get_entries(&*pool, folder_id.as_deref(), limit, offset, include_archived)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn move_entry_to_folder(
    pool: State<'_, DbPool>,
    entry_id: String,
    folder_id: Option<String>,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    FolderOps::move_entry_to_folder(&*pool, &entry_id, folder_id.as_deref())
        .await
        .map_err(|e| e.to_string())
}

/// Favorite management commands
#[tauri::command]
pub async fn toggle_entry_favorite(
    pool: State<'_, DbPool>,
    entry_id: String,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    EntryOps::toggle_favorite(&*pool, &entry_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_entry_favorite(
    pool: State<'_, DbPool>,
    entry_id: String,
    is_favorite: bool,
) -> Result<bool, String> {
    let pool = pool.lock().await;
    EntryOps::set_favorite(&*pool, &entry_id, is_favorite)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_favorite_entries(
    pool: State<'_, DbPool>,
    limit: i32,
    offset: i32,
) -> Result<Vec<Entry>, String> {
    let pool = pool.lock().await;
    EntryOps::get_favorites(&*pool, limit, offset)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_favorites_count(
    pool: State<'_, DbPool>,
) -> Result<i32, String> {
    let pool = pool.lock().await;
    EntryOps::get_favorites_count(&*pool)
        .await
        .map_err(|e| e.to_string())
}