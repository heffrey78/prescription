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
    // Simple health check - try to get suggestions
    let service = search_service.lock().await;
    match service.suggest("test", 1).await {
        Ok(_) => Ok(true),
        Err(e) => {
            log::warn!("Search service health check failed: {}", e);
            Ok(false) // Return false but don't error - search might be partially working
        }
    }
}