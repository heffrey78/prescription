//! Search-related Tauri command handlers

use crate::search::{SearchService, SearchQuery, SearchResult, SearchMetrics};
use std::sync::Arc;
use tauri::State;
use tokio::sync::Mutex;

/// Search service state
type SearchServiceState = Arc<Mutex<SearchService>>;

/// Perform hybrid search across all content
#[tauri::command]
pub async fn search_content(
    search_service: State<'_, SearchServiceState>,
    query: SearchQuery,
) -> Result<(Vec<SearchResult>, SearchMetrics), String> {
    let service = search_service.lock().await;
    service.search(query)
        .await
        .map_err(|e| e.to_string())
}

/// Get search suggestions based on partial query
#[tauri::command]
pub async fn get_search_suggestions(
    search_service: State<'_, SearchServiceState>,
    partial_query: String,
    limit: i32,
) -> Result<Vec<String>, String> {
    let service = search_service.lock().await;
    service.suggest(&partial_query, limit)
        .await
        .map_err(|e| e.to_string())
}

/// Get search facets for filtering
#[tauri::command]
pub async fn get_search_facets(
    search_service: State<'_, SearchServiceState>,
    query: SearchQuery,
) -> Result<std::collections::HashMap<String, Vec<String>>, String> {
    let service = search_service.lock().await;
    service.get_facets(&query)
        .await
        .map_err(|e| e.to_string())
}

/// Test search service health
#[tauri::command]
pub async fn search_health_check(
    search_service: State<'_, SearchServiceState>,
) -> Result<bool, String> {
    let service = search_service.lock().await;
    Ok(service.health_check().await)
}

/// Get search cache statistics
#[tauri::command]
pub async fn get_search_cache_stats(
    search_service: State<'_, SearchServiceState>,
) -> Result<crate::search::cache::SearchCacheStats, String> {
    let service = search_service.lock().await;
    Ok(service.get_cache_stats().await)
}

/// Clear search cache
#[tauri::command]
pub async fn clear_search_cache(
    search_service: State<'_, SearchServiceState>,
) -> Result<(), String> {
    let service = search_service.lock().await;
    service.clear_cache().await;
    Ok(())
}

/// Cleanup expired cache entries
#[tauri::command]
pub async fn cleanup_search_cache(
    search_service: State<'_, SearchServiceState>,
) -> Result<usize, String> {
    let service = search_service.lock().await;
    Ok(service.cleanup_cache().await)
}

/// Get comprehensive performance metrics
#[tauri::command]
pub async fn get_search_performance_metrics(
    search_service: State<'_, SearchServiceState>,
) -> Result<crate::search::monitoring::SearchPerformanceMetrics, String> {
    let service = search_service.lock().await;
    Ok(service.get_performance_metrics().await)
}

/// Get performance report
#[tauri::command]
pub async fn get_search_performance_report(
    search_service: State<'_, SearchServiceState>,
) -> Result<String, String> {
    let service = search_service.lock().await;
    Ok(service.get_performance_report().await)
}

/// Get slow queries for optimization
#[tauri::command]
pub async fn get_slow_search_queries(
    search_service: State<'_, SearchServiceState>,
    limit: usize,
) -> Result<Vec<crate::search::monitoring::SlowQueryRecord>, String> {
    let service = search_service.lock().await;
    Ok(service.get_slow_queries(limit).await)
}

/// Get popular queries for analytics
#[tauri::command]
pub async fn get_popular_search_queries(
    search_service: State<'_, SearchServiceState>,
    limit: usize,
) -> Result<Vec<(String, u64)>, String> {
    let service = search_service.lock().await;
    Ok(service.get_popular_queries(limit).await)
}

/// Queue entry for background indexing
#[tauri::command]
pub async fn queue_entry_for_indexing(
    search_service: State<'_, SearchServiceState>,
    entry_id: String,
    content: String,
    title: String,
    tags: Vec<String>,
    word_count: Option<i32>,
) -> Result<String, String> {
    let service = search_service.lock().await;
    service.queue_entry_indexing(entry_id, content, title, tags, word_count)
        .await
        .map_err(|e| e.to_string())
}

/// Queue entry removal from indexes
#[tauri::command]
pub async fn queue_entry_for_removal(
    search_service: State<'_, SearchServiceState>,
    entry_id: String,
) -> Result<String, String> {
    let service = search_service.lock().await;
    service.queue_entry_removal(entry_id)
        .await
        .map_err(|e| e.to_string())
}

/// Queue entry update in indexes
#[tauri::command]
pub async fn queue_entry_for_update(
    search_service: State<'_, SearchServiceState>,
    entry_id: String,
    content: String,
    title: String,
    tags: Vec<String>,
    word_count: Option<i32>,
) -> Result<String, String> {
    let service = search_service.lock().await;
    service.queue_entry_update(entry_id, content, title, tags, word_count)
        .await
        .map_err(|e| e.to_string())
}

/// Get background indexing statistics
#[tauri::command]
pub async fn get_indexing_stats(
    search_service: State<'_, SearchServiceState>,
) -> Result<crate::search::background::BackgroundIndexingStats, String> {
    let service = search_service.lock().await;
    Ok(service.get_indexing_stats().await)
}

/// Get indexing task status
#[tauri::command]
pub async fn get_indexing_task_status(
    search_service: State<'_, SearchServiceState>,
    task_id: String,
) -> Result<Option<crate::search::background::TaskStatus>, String> {
    let service = search_service.lock().await;
    Ok(service.get_task_status(&task_id).await)
}

/// Clear indexing queue
#[tauri::command]
pub async fn clear_indexing_queue(
    search_service: State<'_, SearchServiceState>,
) -> Result<(), String> {
    let service = search_service.lock().await;
    service.clear_indexing_queue().await;
    Ok(())
}