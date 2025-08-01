//! Hybrid search system combining FTS5 and vector similarity
//! 
//! This module provides a unified search interface that combines:
//! - SQLite FTS5 for exact keyword matching
//! - Vector similarity search for semantic matching
//! - Result ranking and merging algorithms

pub mod fts;
pub mod vector;
pub mod orchestrator;
pub mod ranking;
pub mod cache;
pub mod monitoring;
pub mod background;
pub mod query_optimizer;

use crate::database::DatabasePool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Search query parameters
#[derive(Debug, Clone, Deserialize)]
pub struct SearchQuery {
    /// The search query text
    pub query: String,
    /// Search mode preference
    pub mode: SearchMode,
    /// Maximum number of results
    pub limit: i32,
    /// Offset for pagination
    pub offset: i32,
    /// Optional filters
    pub filters: Option<SearchFilters>,
    /// Include archived entries
    pub include_archived: bool,
}

/// Search mode determines how the query is processed
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum SearchMode {
    /// Use both FTS and vector search, merge results
    Hybrid,
    /// Only use FTS5 for exact keyword matching
    Keywords,
    /// Only use vector similarity search
    Semantic,
    /// Automatically choose best mode based on query
    Auto,
}

/// Search filters for narrowing results
#[derive(Debug, Clone, Deserialize)]
pub struct SearchFilters {
    /// Filter by specific tags
    pub tags: Option<Vec<String>>,
    /// Date range filters
    pub date_range: Option<DateRange>,
    /// Minimum word count
    pub min_words: Option<i32>,
    /// Maximum word count
    pub max_words: Option<i32>,
    /// Content type filters
    pub content_types: Option<Vec<String>>,
}

/// Date range for filtering search results
#[derive(Debug, Clone, Deserialize)]
pub struct DateRange {
    pub start: Option<chrono::DateTime<chrono::Utc>>,
    pub end: Option<chrono::DateTime<chrono::Utc>>,
}

/// Unified search result
#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    /// Entry ID
    pub id: String,
    /// Entry title
    pub title: String,
    /// Entry content path
    pub content_path: String,
    /// Search relevance score (0.0 - 1.0)
    pub score: f32,
    /// Search result type
    pub result_type: SearchResultType,
    /// Matching snippets with highlighting
    pub snippets: Vec<SearchSnippet>,
    /// Entry metadata
    pub metadata: SearchResultMetadata,
}

/// Type of search result for UI rendering
#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum SearchResultType {
    /// Exact keyword match from FTS5
    KeywordMatch,
    /// Semantic similarity match from vector search
    SemanticMatch,
    /// Combined score from both search types
    HybridMatch,
}

/// Search snippet with highlighting
#[derive(Debug, Clone, Serialize)]
pub struct SearchSnippet {
    /// Snippet text with highlighting markers
    pub text: String,
    /// Snippet type (title, content, metadata)
    pub snippet_type: SnippetType,
    /// Character offset in original text
    pub offset: usize,
}

/// Type of content snippet
#[derive(Debug, Clone, Serialize)]
pub enum SnippetType {
    Title,
    Content,
    Metadata,
}

/// Search result metadata
#[derive(Debug, Clone, Serialize)]
pub struct SearchResultMetadata {
    /// Entry creation date
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// Entry last update date
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// Word count
    pub word_count: Option<i32>,
    /// Character count
    pub character_count: Option<i32>,
    /// Associated tags
    pub tags: Vec<String>,
    /// Is archived
    pub is_archived: bool,
}

/// Search performance metrics
#[derive(Debug, Clone, Serialize)]
pub struct SearchMetrics {
    /// Total search time in milliseconds
    pub total_time_ms: u64,
    /// FTS5 search time in milliseconds
    pub fts_time_ms: u64,
    /// Vector search time in milliseconds  
    pub vector_time_ms: u64,
    /// Result merging time in milliseconds
    pub merge_time_ms: u64,
    /// Total results found before limiting
    pub total_results: i32,
    /// Number of FTS5 results
    pub fts_results: i32,
    /// Number of vector results
    pub vector_results: i32,
    /// Search mode used
    pub mode_used: SearchMode,
}

/// Main search service error types
#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    
    #[error("FTS search error: {0}")]
    FtsError(String),
    
    #[error("Vector search error: {0}")]
    VectorError(String),
    
    #[error("Query parsing error: {0}")]
    QueryParseError(String),
    
    #[error("Invalid search parameters: {0}")]
    InvalidParameters(String),
    
    #[error("Search timeout after {timeout_ms}ms")]
    Timeout { timeout_ms: u64 },
}

/// Main search service interface
pub struct SearchService {
    fts_engine: fts::FtsEngine,
    vector_engine: vector::VectorEngine,
    orchestrator: orchestrator::SearchOrchestrator,
    search_cache: cache::SearchCache,
    query_cache: cache::QueryCache,
    performance_monitor: monitoring::SearchPerformanceMonitor,
    background_indexing: background::BackgroundIndexingService,
    query_optimizer: query_optimizer::QueryOptimizer,
}

impl SearchService {
    /// Create a new search service instance
    pub async fn new(pool: DatabasePool) -> Result<Self, SearchError> {
        let fts_engine = fts::FtsEngine::new(pool.clone()).await?;
        let vector_engine = vector::VectorEngine::new(pool.clone()).await?;
        let orchestrator = orchestrator::SearchOrchestrator::new();
        
        // Initialize caches with default configuration
        let cache_config = cache::SearchCacheConfig::default();
        let search_cache = cache::SearchCache::new(cache_config.clone());
        let query_cache = cache::QueryCache::new(cache_config);
        
        // Initialize performance monitoring
        let monitoring_config = monitoring::MonitoringConfig::default();
        let performance_monitor = monitoring::SearchPerformanceMonitor::new(monitoring_config);
        
        // Initialize background indexing
        let indexing_config = background::BackgroundIndexingConfig::default();
        let background_indexing = background::BackgroundIndexingService::new(pool.clone(), indexing_config).await?;
        
        // Initialize query optimizer
        let optimizer_config = query_optimizer::AdaptiveCacheConfig::default();
        let query_optimizer = query_optimizer::QueryOptimizer::new(optimizer_config);
        
        Ok(Self {
            fts_engine,
            vector_engine,
            orchestrator,
            search_cache,
            query_cache,
            performance_monitor,
            background_indexing,
            query_optimizer,
        })
    }
    
    /// Perform a hybrid search across all content
    pub async fn search(&self, query: SearchQuery) -> Result<(Vec<SearchResult>, SearchMetrics), SearchError> {
        let start_time = std::time::Instant::now();
        
        // Create cache key
        let cache_key = cache::SearchCacheKey::from_query(&query);
        
        // Check cache first
        if let Some((cached_results, mut cached_metrics)) = self.search_cache.get(&cache_key).await {
            // Update metrics to show this was from cache
            cached_metrics.total_time_ms = start_time.elapsed().as_millis() as u64;
            
            // Record cache hit in performance monitoring
            self.performance_monitor.record_search(
                &query.query,
                cached_metrics.mode_used.clone(),
                &cached_metrics,
                true, // cache hit
                None,
            ).await;
            
            return Ok((cached_results, cached_metrics));
        }
        
        // Determine search mode
        let search_mode = match &query.mode {
            SearchMode::Auto => {
                // Check query cache for suggested mode
                if let Some(suggested) = self.query_cache.get_suggested_mode(&query.query).await {
                    suggested
                } else {
                    self.determine_search_mode(&query.query)
                }
            },
            mode => mode.clone(),
        };
        
        // Execute search based on mode
        let search_start = std::time::Instant::now();
        let mut search_error = None;
        
        let results = match search_mode {
            SearchMode::Hybrid => {
                match self.orchestrator.hybrid_search(
                    &self.fts_engine,
                    &self.vector_engine,
                    &query
                ).await {
                    Ok(results) => results,
                    Err(e) => {
                        search_error = Some(e.to_string());
                        return Err(e);
                    }
                }
            },
            SearchMode::Keywords => {
                match self.fts_engine.search(&query).await {
                    Ok(results) => results,
                    Err(e) => {
                        search_error = Some(e.to_string());
                        return Err(e);
                    }
                }
            },
            SearchMode::Semantic => {
                match self.vector_engine.search(&query).await {
                    Ok(results) => results,
                    Err(e) => {
                        search_error = Some(e.to_string());
                        return Err(e);
                    }
                }
            },
            SearchMode::Auto => unreachable!(), // Already resolved above
        };
        
        let search_time = search_start.elapsed();
        let total_time = start_time.elapsed();
        
        // Create metrics
        let metrics = SearchMetrics {
            total_time_ms: total_time.as_millis() as u64,
            fts_time_ms: 0, // Will be populated by individual engines in future
            vector_time_ms: 0,
            merge_time_ms: 0,
            total_results: results.len() as i32,
            fts_results: 0,
            vector_results: 0,
            mode_used: search_mode.clone(),
        };
        
        // Record performance metrics
        self.performance_monitor.record_search(
            &query.query,
            search_mode.clone(),
            &metrics,
            false, // cache miss
            search_error,
        ).await;
        
        // Cache the results
        self.search_cache.put(cache_key, results.clone(), metrics.clone()).await;
        
        // Record query performance
        self.query_cache.record_query(
            &query.query, 
            search_mode, 
            search_time.as_millis() as f32
        ).await;
        
        Ok((results, metrics))
    }
    
    /// Get search suggestions based on partial query
    pub async fn suggest(&self, partial_query: &str, limit: i32) -> Result<Vec<String>, SearchError> {
        self.fts_engine.suggest(partial_query, limit).await
    }
    
    /// Get search facets for filtering
    pub async fn get_facets(&self, query: &SearchQuery) -> Result<HashMap<String, Vec<String>>, SearchError> {
        let mut facets = HashMap::new();
        
        // Get tag facets
        if let Ok(tags) = self.fts_engine.get_tag_facets(query).await {
            facets.insert("tags".to_string(), tags);
        }
        
        // Get date facets
        if let Ok(dates) = self.fts_engine.get_date_facets(query).await {
            facets.insert("dates".to_string(), dates);
        }
        
        Ok(facets)
    }
    
    /// Get cache statistics
    pub async fn get_cache_stats(&self) -> cache::SearchCacheStats {
        self.search_cache.stats().await
    }
    
    /// Clear search cache
    pub async fn clear_cache(&self) {
        self.search_cache.clear().await;
    }
    
    /// Cleanup expired cache entries
    pub async fn cleanup_cache(&self) -> usize {
        self.search_cache.cleanup_expired().await
    }
    
    /// Check if search service is healthy
    pub async fn health_check(&self) -> bool {
        let cache_healthy = self.search_cache.is_healthy().await;
        let performance_healthy = self.performance_monitor.is_healthy().await;
        let indexing_healthy = self.background_indexing.is_healthy().await;
        cache_healthy && performance_healthy && indexing_healthy
    }
    
    /// Get popular queries for analytics
    pub async fn get_popular_queries(&self, limit: usize) -> Vec<(String, u64)> {
        self.query_cache.get_popular_queries(limit).await
    }
    
    /// Get comprehensive performance metrics
    pub async fn get_performance_metrics(&self) -> monitoring::SearchPerformanceMetrics {
        let cache_stats = self.get_cache_stats().await;
        self.performance_monitor.get_metrics(&cache_stats).await
    }
    
    /// Get performance report
    pub async fn get_performance_report(&self) -> String {
        let cache_stats = self.get_cache_stats().await;
        self.performance_monitor.generate_report(&cache_stats).await
    }
    
    /// Get top slow queries for optimization
    pub async fn get_slow_queries(&self, limit: usize) -> Vec<monitoring::SlowQueryRecord> {
        self.performance_monitor.get_top_slow_queries(limit).await
    }
    
    /// Aggregate performance statistics
    pub async fn aggregate_performance_stats(&self) {
        self.performance_monitor.aggregate_stats().await;
    }
    
    /// Queue entry for background indexing
    pub async fn queue_entry_indexing(
        &self,
        entry_id: String,
        content: String,
        title: String,
        tags: Vec<String>,
        word_count: Option<i32>,
    ) -> Result<String, SearchError> {
        let metadata = background::IndexingMetadata {
            title,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            tags,
            word_count,
            content_hash: None,
        };
        
        self.background_indexing
            .queue_entry_indexing(entry_id, content, metadata, background::TaskPriority::Normal)
            .await
    }
    
    /// Queue entry removal from indexes
    pub async fn queue_entry_removal(&self, entry_id: String) -> Result<String, SearchError> {
        self.background_indexing
            .queue_entry_removal(entry_id, background::TaskPriority::High)
            .await
    }
    
    /// Queue entry update in indexes
    pub async fn queue_entry_update(
        &self,
        entry_id: String,
        content: String,
        title: String,
        tags: Vec<String>,
        word_count: Option<i32>,
    ) -> Result<String, SearchError> {
        let metadata = background::IndexingMetadata {
            title,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            tags,
            word_count,
            content_hash: None,
        };
        
        self.background_indexing
            .queue_entry_update(entry_id, content, metadata, background::TaskPriority::Normal)
            .await
    }
    
    /// Get background indexing statistics
    pub async fn get_indexing_stats(&self) -> background::BackgroundIndexingStats {
        self.background_indexing.get_stats().await
    }
    
    /// Get indexing task status
    pub async fn get_task_status(&self, task_id: &str) -> Option<background::TaskStatus> {
        self.background_indexing.get_task_status(task_id).await
    }
    
    /// Clear indexing queue
    pub async fn clear_indexing_queue(&self) {
        self.background_indexing.clear_queue().await;
    }
    
    /// Determine best search mode based on query characteristics
    fn determine_search_mode(&self, query: &str) -> SearchMode {
        // Simple heuristics for mode selection
        let word_count = query.split_whitespace().count();
        let has_quotes = query.contains('"');
        let has_operators = query.contains("AND") || query.contains("OR") || query.contains("NOT");
        
        match (word_count, has_quotes, has_operators) {
            // Single word or exact phrases - prefer FTS
            (1, false, false) | (_, true, _) | (_, _, true) => SearchMode::Keywords,
            // Long queries without operators - prefer semantic
            (n, false, false) if n > 5 => SearchMode::Semantic,
            // Medium queries - use hybrid
            _ => SearchMode::Hybrid,
        }
    }
}

/// Helper function to highlight text with markers
pub fn highlight_text(text: &str, terms: &[String], start_marker: &str, end_marker: &str) -> String {
    let mut result = text.to_string();
    
    for term in terms {
        let highlighted = format!("{}{}{}", start_marker, term, end_marker);
        result = result.replace(term, &highlighted);
    }
    
    result
}

/// Helper function to extract text snippets around matches
pub fn extract_snippets(
    text: &str, 
    terms: &[String], 
    snippet_length: usize,
    max_snippets: usize
) -> Vec<String> {
    let mut snippets = Vec::new();
    let text_lower = text.to_lowercase();
    
    for term in terms.iter().take(max_snippets) {
        let term_lower = term.to_lowercase();
        if let Some(pos) = text_lower.find(&term_lower) {
            let start = pos.saturating_sub(snippet_length / 2);
            let end = std::cmp::min(pos + term.len() + snippet_length / 2, text.len());
            
            let mut snippet = text[start..end].to_string();
            
            // Add ellipsis if needed
            if start > 0 {
                snippet = format!("...{}", snippet);
            }
            if end < text.len() {
                snippet = format!("{}...", snippet);
            }
            
            snippets.push(snippet);
        }
    }
    
    if snippets.is_empty() && !text.is_empty() {
        // No matches found, return beginning of text
        let end = std::cmp::min(snippet_length, text.len());
        let mut snippet = text[0..end].to_string();
        if end < text.len() {
            snippet = format!("{}...", snippet);
        }
        snippets.push(snippet);
    }
    
    snippets
}