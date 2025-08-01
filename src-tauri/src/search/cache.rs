use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc, Duration};
use serde::{Serialize, Deserialize};
use crate::search::{SearchResult, SearchMetrics, SearchQuery, SearchMode};

/// Cache configuration
#[derive(Debug, Clone)]
pub struct SearchCacheConfig {
    /// Maximum number of cached search results
    pub max_entries: usize,
    /// Time-to-live for cached results in seconds
    pub ttl_seconds: i64,
    /// Maximum memory usage in MB (soft limit)
    pub max_memory_mb: usize,
    /// Enable cache compression
    pub enable_compression: bool,
    /// Cache hit ratio threshold for performance monitoring
    pub hit_ratio_threshold: f32,
}

impl Default for SearchCacheConfig {
    fn default() -> Self {
        Self {
            max_entries: 1000,
            ttl_seconds: 3600, // 1 hour
            max_memory_mb: 100,
            enable_compression: false,
            hit_ratio_threshold: 0.7,
        }
    }
}

/// Cache key for search results
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SearchCacheKey {
    pub query: String,
    pub mode: SearchMode,
    pub limit: i32,
    pub offset: i32,
    pub filters_hash: u64,
    pub include_archived: bool,
}

impl SearchCacheKey {
    pub fn from_query(query: &SearchQuery) -> Self {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        
        // Hash filters for comparison
        if let Some(filters) = &query.filters {
            filters.tags.hash(&mut hasher);
            if let Some(date_range) = &filters.date_range {
                date_range.start.hash(&mut hasher);
                date_range.end.hash(&mut hasher);
            }
            filters.min_words.hash(&mut hasher);
            filters.max_words.hash(&mut hasher);
            filters.content_types.hash(&mut hasher);
        }
        
        Self {
            query: query.query.clone(),
            mode: query.mode.clone(),
            limit: query.limit,
            offset: query.offset,
            filters_hash: hasher.finish(),
            include_archived: query.include_archived,
        }
    }
}

/// Cached search result entry
#[derive(Debug, Clone)]
pub struct CachedSearchResult {
    pub results: Vec<SearchResult>,
    pub metrics: SearchMetrics,
    pub cached_at: DateTime<Utc>,
    pub access_count: u64,
    pub last_accessed: DateTime<Utc>,
    pub estimated_size_bytes: usize,
}

impl CachedSearchResult {
    pub fn new(results: Vec<SearchResult>, metrics: SearchMetrics) -> Self {
        let estimated_size = Self::estimate_size(&results, &metrics);
        let now = Utc::now();
        
        Self {
            results,
            metrics,
            cached_at: now,
            access_count: 0,
            last_accessed: now,
            estimated_size_bytes: estimated_size,
        }
    }
    
    pub fn is_expired(&self, ttl_seconds: i64) -> bool {
        let expiry = self.cached_at + Duration::seconds(ttl_seconds);
        Utc::now() > expiry
    }
    
    pub fn touch(&mut self) {
        self.access_count += 1;
        self.last_accessed = Utc::now();
    }
    
    fn estimate_size(results: &[SearchResult], metrics: &SearchMetrics) -> usize {
        let mut size = std::mem::size_of::<SearchMetrics>();
        
        for result in results {
            size += result.id.len();
            size += result.title.len();
            size += result.content_path.len();
            size += std::mem::size_of::<f32>(); // score
            size += std::mem::size_of::<crate::search::SearchResultType>();
            
            for snippet in &result.snippets {
                size += snippet.text.len();
                size += std::mem::size_of::<crate::search::SnippetType>();
                size += std::mem::size_of::<usize>(); // offset
            }
            
            // Metadata
            size += std::mem::size_of::<DateTime<Utc>>() * 2; // created_at, updated_at
            size += std::mem::size_of::<Option<i32>>() * 2; // word_count, character_count
            for tag in &result.metadata.tags {
                size += tag.len();
            }
            size += std::mem::size_of::<bool>(); // is_archived
        }
        
        size
    }
}

/// Cache statistics for monitoring
#[derive(Debug, Clone, Serialize)]
pub struct SearchCacheStats {
    pub total_entries: usize,
    pub total_memory_bytes: usize,
    pub total_memory_mb: f32,
    pub hit_count: u64,
    pub miss_count: u64,
    pub hit_ratio: f32,
    pub eviction_count: u64,
    pub expired_count: u64,
    pub oldest_entry_age_seconds: i64,
    pub newest_entry_age_seconds: i64,
    pub average_access_count: f32,
}

/// Search result cache with TTL and LRU eviction
pub struct SearchCache {
    cache: Arc<RwLock<HashMap<SearchCacheKey, CachedSearchResult>>>,
    config: SearchCacheConfig,
    stats: Arc<RwLock<SearchCacheInternalStats>>,
}

#[derive(Debug, Default)]
struct SearchCacheInternalStats {
    hit_count: u64,
    miss_count: u64,
    eviction_count: u64,
    expired_count: u64,
}

impl SearchCache {
    pub fn new(config: SearchCacheConfig) -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
            config,
            stats: Arc::new(RwLock::new(SearchCacheInternalStats::default())),
        }
    }
    
    /// Get cached search results
    pub async fn get(&self, key: &SearchCacheKey) -> Option<(Vec<SearchResult>, SearchMetrics)> {
        let mut cache = self.cache.write().await;
        let mut stats = self.stats.write().await;
        
        if let Some(cached) = cache.get_mut(key) {
            // Check if expired
            if cached.is_expired(self.config.ttl_seconds) {
                cache.remove(key);
                stats.expired_count += 1;
                stats.miss_count += 1;
                return None;
            }
            
            // Update access stats
            cached.touch();
            stats.hit_count += 1;
            
            Some((cached.results.clone(), cached.metrics.clone()))
        } else {
            stats.miss_count += 1;
            None
        }
    }
    
    /// Store search results in cache
    pub async fn put(&self, key: SearchCacheKey, results: Vec<SearchResult>, metrics: SearchMetrics) {
        let mut cache = self.cache.write().await;
        let cached_result = CachedSearchResult::new(results, metrics);
        
        // Check if we need to make space
        if cache.len() >= self.config.max_entries {
            self.evict_lru(&mut cache).await;
        }
        
        // Check memory usage
        let total_memory = self.calculate_total_memory(&cache).await;
        if total_memory + cached_result.estimated_size_bytes > self.config.max_memory_mb * 1024 * 1024 {
            self.evict_by_memory(&mut cache, cached_result.estimated_size_bytes).await;
        }
        
        cache.insert(key, cached_result);
    }
    
    /// Clear expired entries
    pub async fn cleanup_expired(&self) -> usize {
        let mut cache = self.cache.write().await;
        let mut stats = self.stats.write().await;
        
        let initial_size = cache.len();
        cache.retain(|_, cached| {
            if cached.is_expired(self.config.ttl_seconds) {
                stats.expired_count += 1;
                false
            } else {
                true
            }
        });
        
        initial_size - cache.len()
    }
    
    /// Clear all cached entries
    pub async fn clear(&self) {
        let mut cache = self.cache.write().await;
        cache.clear();
    }
    
    /// Get cache statistics
    pub async fn stats(&self) -> SearchCacheStats {
        let cache = self.cache.read().await;
        let stats = self.stats.read().await;
        
        let total_entries = cache.len();
        let total_memory_bytes = self.calculate_total_memory_sync(&cache);
        let total_requests = stats.hit_count + stats.miss_count;
        let hit_ratio = if total_requests > 0 {
            stats.hit_count as f32 / total_requests as f32
        } else {
            0.0
        };
        
        let now = Utc::now();
        let mut oldest_age = 0i64;
        let mut newest_age = i64::MAX;
        let mut total_access_count = 0u64;
        
        for cached in cache.values() {
            let age = (now - cached.cached_at).num_seconds();
            oldest_age = oldest_age.max(age);
            newest_age = newest_age.min(age);
            total_access_count += cached.access_count;
        }
        
        if newest_age == i64::MAX {
            newest_age = 0;
        }
        
        let average_access_count = if total_entries > 0 {
            total_access_count as f32 / total_entries as f32
        } else {
            0.0
        };
        
        SearchCacheStats {
            total_entries,
            total_memory_bytes,
            total_memory_mb: total_memory_bytes as f32 / (1024.0 * 1024.0),
            hit_count: stats.hit_count,
            miss_count: stats.miss_count,
            hit_ratio,
            eviction_count: stats.eviction_count,
            expired_count: stats.expired_count,
            oldest_entry_age_seconds: oldest_age,
            newest_entry_age_seconds: newest_age,
            average_access_count,
        }
    }
    
    /// Check if cache performance is healthy
    pub async fn is_healthy(&self) -> bool {
        let stats = self.stats().await;
        
        // Check hit ratio
        if stats.hit_ratio < self.config.hit_ratio_threshold && stats.hit_count + stats.miss_count > 100 {
            return false;
        }
        
        // Check memory usage
        if stats.total_memory_mb > self.config.max_memory_mb as f32 * 1.1 {
            return false;
        }
        
        true
    }
    
    /// Evict least recently used entry
    async fn evict_lru(&self, cache: &mut HashMap<SearchCacheKey, CachedSearchResult>) {
        if cache.is_empty() {
            return;
        }
        
        let mut oldest_key = None;
        let mut oldest_time = DateTime::<Utc>::MAX_UTC;
        
        for (key, cached) in cache.iter() {
            if cached.last_accessed < oldest_time {
                oldest_time = cached.last_accessed;
                oldest_key = Some(key.clone());
            }
        }
        
        if let Some(key) = oldest_key {
            cache.remove(&key);
            let mut stats = self.stats.write().await;
            stats.eviction_count += 1;
        }
    }
    
    /// Evict entries to free up memory
    async fn evict_by_memory(&self, cache: &mut HashMap<SearchCacheKey, CachedSearchResult>, needed_bytes: usize) {
        let mut freed_bytes = 0;
        let mut keys_to_remove = Vec::new();
        
        // Sort by last accessed time (oldest first)
        let mut entries: Vec<_> = cache.iter().collect();
        entries.sort_by_key(|(_, cached)| cached.last_accessed);
        
        for (key, cached) in entries {
            if freed_bytes >= needed_bytes {
                break;
            }
            
            keys_to_remove.push(key.clone());
            freed_bytes += cached.estimated_size_bytes;
        }
        
        let mut stats = self.stats.write().await;
        for key in keys_to_remove {
            cache.remove(&key);
            stats.eviction_count += 1;
        }
    }
    
    async fn calculate_total_memory(&self, cache: &HashMap<SearchCacheKey, CachedSearchResult>) -> usize {
        cache.values().map(|cached| cached.estimated_size_bytes).sum()
    }
    
    fn calculate_total_memory_sync(&self, cache: &HashMap<SearchCacheKey, CachedSearchResult>) -> usize {
        cache.values().map(|cached| cached.estimated_size_bytes).sum()
    }
}

/// Query cache for storing frequently accessed queries
pub struct QueryCache {
    cache: Arc<RwLock<HashMap<String, QueryCacheEntry>>>,
    config: SearchCacheConfig,
}

#[derive(Debug, Clone)]
struct QueryCacheEntry {
    suggested_mode: SearchMode,
    access_count: u64,
    last_accessed: DateTime<Utc>,
    average_execution_time_ms: f32,
}

impl QueryCache {
    pub fn new(config: SearchCacheConfig) -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
            config,
        }
    }
    
    /// Get suggested search mode for a query
    pub async fn get_suggested_mode(&self, query: &str) -> Option<SearchMode> {
        let mut cache = self.cache.write().await;
        
        if let Some(entry) = cache.get_mut(query) {
            entry.access_count += 1;
            entry.last_accessed = Utc::now();
            Some(entry.suggested_mode.clone())
        } else {
            None
        }
    }
    
    /// Record query execution statistics
    pub async fn record_query(&self, query: &str, mode: SearchMode, execution_time_ms: f32) {
        let mut cache = self.cache.write().await;
        
        match cache.get_mut(query) {
            Some(entry) => {
                entry.access_count += 1;
                entry.last_accessed = Utc::now();
                // Update moving average
                entry.average_execution_time_ms = 
                    (entry.average_execution_time_ms + execution_time_ms) / 2.0;
            }
            None => {
                if cache.len() >= self.config.max_entries {
                    // Remove oldest entry
                    let oldest_key = cache.iter()
                        .min_by_key(|(_, entry)| entry.last_accessed)
                        .map(|(key, _)| key.clone());
                    
                    if let Some(key) = oldest_key {
                        cache.remove(&key);
                    }
                }
                
                cache.insert(query.to_string(), QueryCacheEntry {
                    suggested_mode: mode,
                    access_count: 1,
                    last_accessed: Utc::now(),
                    average_execution_time_ms: execution_time_ms,
                });
            }
        }
    }
    
    /// Get popular queries for analytics
    pub async fn get_popular_queries(&self, limit: usize) -> Vec<(String, u64)> {
        let cache = self.cache.read().await;
        let mut queries: Vec<_> = cache.iter()
            .map(|(query, entry)| (query.clone(), entry.access_count))
            .collect();
        
        queries.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        queries.truncate(limit);
        queries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{SearchResultType, SearchSnippet, SnippetType, SearchResultMetadata};
    
    fn create_test_result() -> SearchResult {
        SearchResult {
            id: "test-1".to_string(),
            title: "Test Entry".to_string(),
            content_path: "/test/path".to_string(),
            score: 0.85,
            result_type: SearchResultType::KeywordMatch,
            snippets: vec![
                SearchSnippet {
                    text: "This is a test snippet".to_string(),
                    snippet_type: SnippetType::Content,
                    offset: 0,
                }
            ],
            metadata: SearchResultMetadata {
                created_at: Utc::now(),
                updated_at: Utc::now(),
                word_count: Some(100),
                character_count: Some(500),
                tags: vec!["test".to_string()],
                is_archived: false,
            },
        }
    }
    
    fn create_test_metrics() -> SearchMetrics {
        SearchMetrics {
            total_time_ms: 150,
            fts_time_ms: 75,
            vector_time_ms: 50,
            merge_time_ms: 25,
            total_results: 1,
            fts_results: 1,
            vector_results: 0,
            mode_used: SearchMode::Keywords,
        }
    }
    
    #[tokio::test]
    async fn test_cache_put_and_get() {
        let config = SearchCacheConfig::default();
        let cache = SearchCache::new(config);
        
        let key = SearchCacheKey {
            query: "test query".to_string(),
            mode: SearchMode::Keywords,
            limit: 10,
            offset: 0,
            filters_hash: 0,
            include_archived: false,
        };
        
        let results = vec![create_test_result()];
        let metrics = create_test_metrics();
        
        // Cache should be empty initially
        assert!(cache.get(&key).await.is_none());
        
        // Put result in cache
        cache.put(key.clone(), results.clone(), metrics.clone()).await;
        
        // Should be able to retrieve it
        let cached = cache.get(&key).await;
        assert!(cached.is_some());
        
        let (cached_results, cached_metrics) = cached.unwrap();
        assert_eq!(cached_results.len(), 1);
        assert_eq!(cached_results[0].id, "test-1");
        assert_eq!(cached_metrics.total_time_ms, 150);
    }
    
    #[tokio::test]
    async fn test_cache_expiration() {
        let mut config = SearchCacheConfig::default();
        config.ttl_seconds = 1; // 1 second TTL
        let cache = SearchCache::new(config);
        
        let key = SearchCacheKey {
            query: "test query".to_string(),
            mode: SearchMode::Keywords,
            limit: 10,
            offset: 0,
            filters_hash: 0,
            include_archived: false,
        };
        
        let results = vec![create_test_result()];
        let metrics = create_test_metrics();
        
        // Put result in cache
        cache.put(key.clone(), results, metrics).await;
        
        // Should be retrievable immediately
        assert!(cache.get(&key).await.is_some());
        
        // Wait for expiration
        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
        
        // Should be expired now
        assert!(cache.get(&key).await.is_none());
    }
    
    #[tokio::test]
    async fn test_cache_stats() {
        let cache = SearchCache::new(SearchCacheConfig::default());
        
        let key = SearchCacheKey {
            query: "test query".to_string(),
            mode: SearchMode::Keywords,
            limit: 10,
            offset: 0,
            filters_hash: 0,
            include_archived: false,
        };
        
        let results = vec![create_test_result()];
        let metrics = create_test_metrics();
        
        // Initial stats
        let stats = cache.stats().await;
        assert_eq!(stats.total_entries, 0);
        assert_eq!(stats.hit_count, 0);
        assert_eq!(stats.miss_count, 0);
        
        // Miss
        cache.get(&key).await;
        let stats = cache.stats().await;
        assert_eq!(stats.miss_count, 1);
        assert_eq!(stats.hit_ratio, 0.0);
        
        // Put and hit
        cache.put(key.clone(), results, metrics).await;
        cache.get(&key).await;
        
        let stats = cache.stats().await;
        assert_eq!(stats.total_entries, 1);
        assert_eq!(stats.hit_count, 1);
        assert_eq!(stats.miss_count, 1);
        assert_eq!(stats.hit_ratio, 0.5);
    }
}