//! Embedding cache system for improved performance

use super::{VectorError, VectorResult, models::*};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc};
use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;

/// Cache configuration
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Maximum number of cached embeddings
    pub max_entries: usize,
    
    /// TTL for cache entries in seconds
    pub ttl_seconds: u64,
    
    /// Enable LRU eviction
    pub enable_lru: bool,
    
    /// Maximum memory usage in MB
    pub max_memory_mb: f32,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_entries: 10000,
            ttl_seconds: 3600, // 1 hour
            enable_lru: true,
            max_memory_mb: 256.0, // 256 MB
        }
    }
}

/// Cache entry with metadata
#[derive(Debug, Clone)]
struct CacheEntry {
    embedding: VectorEmbedding,
    created_at: DateTime<Utc>,
    last_accessed: DateTime<Utc>,
    access_count: u64,
}

impl CacheEntry {
    fn new(embedding: VectorEmbedding) -> Self {
        let now = Utc::now();
        Self {
            embedding,
            created_at: now,
            last_accessed: now,
            access_count: 1,
        }
    }
    
    fn touch(&mut self) {
        self.last_accessed = Utc::now();
        self.access_count += 1;
    }
}

/// Cache key for embeddings
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    text_hash: u64,
    model: String,
    embedding_type: String,
}

impl CacheKey {
    fn new(text: &str, model: &str, embedding_type: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let text_hash = hasher.finish();
        
        Self {
            text_hash,
            model: model.to_string(),
            embedding_type: embedding_type.to_string(),
        }
    }
}

/// Embedding cache with TTL and LRU eviction
pub struct EmbeddingCache {
    cache: Arc<RwLock<HashMap<CacheKey, CacheEntry>>>,
    config: CacheConfig,
    stats: Arc<RwLock<CacheStats>>,
}

/// Cache statistics
#[derive(Debug, Clone, Default)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub current_entries: usize,
    pub total_memory_mb: f32,
    pub hit_rate: f32,
}

impl EmbeddingCache {
    /// Create new embedding cache
    pub fn new(config: CacheConfig) -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
            config,
            stats: Arc::new(RwLock::new(CacheStats::default())),
        }
    }
    
    /// Get embedding from cache
    pub async fn get(
        &self,
        text: &str,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<Option<VectorEmbedding>> {
        let key = CacheKey::new(text, model, embedding_type);
        let mut cache = self.cache.write().await;
        let mut stats = self.stats.write().await;
        
        if let Some(entry) = cache.get_mut(&key) {
            // Check TTL
            let age = Utc::now().signed_duration_since(entry.created_at);
            if age.num_seconds() > self.config.ttl_seconds as i64 {
                // Entry expired
                cache.remove(&key);
                stats.misses += 1;
                return Ok(None);
            }
            
            // Touch entry for LRU
            entry.touch();
            stats.hits += 1;
            stats.hit_rate = stats.hits as f32 / (stats.hits + stats.misses) as f32;
            
            Ok(Some(entry.embedding.clone()))
        } else {
            stats.misses += 1;
            stats.hit_rate = stats.hits as f32 / (stats.hits + stats.misses) as f32;
            Ok(None)
        }
    }
    
    /// Put embedding in cache
    pub async fn put(
        &self,
        text: &str,
        model: &str,
        embedding_type: &str,
        embedding: VectorEmbedding,
    ) -> VectorResult<()> {
        let key = CacheKey::new(text, model, embedding_type);
        let mut cache = self.cache.write().await;
        let mut stats = self.stats.write().await;
        
        // Check if we need to evict entries
        if cache.len() >= self.config.max_entries {
            self.evict_entries(&mut cache, &mut stats).await?;
        }
        
        let entry = CacheEntry::new(embedding);
        cache.insert(key, entry);
        
        // Update stats
        stats.current_entries = cache.len();
        stats.total_memory_mb = self.estimate_memory_usage(&cache);
        
        // Check memory limit
        if stats.total_memory_mb > self.config.max_memory_mb {
            self.evict_by_memory(&mut cache, &mut stats).await?;
        }
        
        Ok(())
    }
    
    /// Clear expired entries
    pub async fn cleanup_expired(&self) -> VectorResult<usize> {
        let mut cache = self.cache.write().await;
        let mut stats = self.stats.write().await;
        
        let now = Utc::now();
        let initial_size = cache.len();
        
        cache.retain(|_, entry| {
            let age = now.signed_duration_since(entry.created_at);
            age.num_seconds() <= self.config.ttl_seconds as i64
        });
        
        let removed = initial_size - cache.len();
        stats.evictions += removed as u64;
        stats.current_entries = cache.len();
        stats.total_memory_mb = self.estimate_memory_usage(&cache);
        
        Ok(removed)
    }
    
    /// Get cache statistics
    pub async fn get_stats(&self) -> CacheStats {
        let cache = self.cache.read().await;
        let mut stats = self.stats.read().await.clone();
        
        stats.current_entries = cache.len();
        stats.total_memory_mb = self.estimate_memory_usage(&cache);
        
        stats
    }
    
    /// Clear entire cache
    pub async fn clear(&self) -> VectorResult<()> {
        let mut cache = self.cache.write().await;
        let mut stats = self.stats.write().await;
        
        cache.clear();
        stats.current_entries = 0;
        stats.total_memory_mb = 0.0;
        
        Ok(())
    }
    
    /// Evict entries using LRU strategy
    async fn evict_entries(
        &self,
        cache: &mut HashMap<CacheKey, CacheEntry>,
        stats: &mut CacheStats,
    ) -> VectorResult<()> {
        if !self.config.enable_lru {
            return Ok(());
        }
        
        // Remove 10% of entries
        let to_remove = (cache.len() as f32 * 0.1).ceil() as usize;
        
        // Sort by last accessed time (LRU)
        let mut entries: Vec<_> = cache.iter().collect();
        entries.sort_by(|a, b| a.1.last_accessed.cmp(&b.1.last_accessed));
        
        // Collect keys to remove before removing them
        let keys_to_remove: Vec<CacheKey> = entries.iter().take(to_remove).map(|(k, _)| (*k).clone()).collect();
        
        // Remove oldest entries
        for key in keys_to_remove {
            cache.remove(&key);
        }
        
        stats.evictions += to_remove as u64;
        Ok(())
    }
    
    /// Evict entries by memory usage
    async fn evict_by_memory(
        &self,
        cache: &mut HashMap<CacheKey, CacheEntry>,
        stats: &mut CacheStats,
    ) -> VectorResult<()> {
        let target_memory = self.config.max_memory_mb * 0.8; // Target 80% of max
        
        // Sort by memory usage (largest first) and access time (LRU)
        let mut entries: Vec<_> = cache.iter().collect();
        entries.sort_by(|a, b| {
            let size_a = self.estimate_entry_size(&a.1.embedding);
            let size_b = self.estimate_entry_size(&b.1.embedding);
            
            // First by size (descending), then by access time (ascending)
            size_b.partial_cmp(&size_a)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.last_accessed.cmp(&b.1.last_accessed))
        });
        
        let mut current_memory = stats.total_memory_mb;
        let mut keys_to_remove = Vec::new();
        
        // Collect keys to remove first
        for (key, entry) in entries.iter() {
            if current_memory <= target_memory {
                break;
            }
            current_memory -= self.estimate_entry_size(&entry.embedding);
            keys_to_remove.push((*key).clone());
        }
        
        // Then remove them
        let removed = keys_to_remove.len();
        for key in keys_to_remove {
            cache.remove(&key);
        }
        
        stats.evictions += removed as u64;
        stats.total_memory_mb = current_memory;
        
        Ok(())
    }
    
    /// Estimate memory usage of entire cache
    fn estimate_memory_usage(&self, cache: &HashMap<CacheKey, CacheEntry>) -> f32 {
        cache.values()
            .map(|entry| self.estimate_entry_size(&entry.embedding))
            .sum()
    }
    
    /// Estimate memory usage of single entry in MB
    fn estimate_entry_size(&self, embedding: &VectorEmbedding) -> f32 {
        let vector_size = embedding.vector.len() * 4; // 4 bytes per f32
        let text_size = embedding.source_text.len();
        let model_size = embedding.model.len();
        let type_size = embedding.embedding_type.len();
        let metadata_size = 100; // Estimated metadata overhead
        
        (vector_size + text_size + model_size + type_size + metadata_size) as f32 / (1024.0 * 1024.0)
    }
}

/// Cache-aware embedding generator
pub struct CachedEmbeddingGenerator {
    generator: Arc<super::embedding::EmbeddingGenerator>,
    cache: Arc<EmbeddingCache>,
}

impl CachedEmbeddingGenerator {
    /// Create new cached embedding generator
    pub fn new(
        generator: Arc<super::embedding::EmbeddingGenerator>,
        cache_config: CacheConfig,
    ) -> Self {
        let cache = Arc::new(EmbeddingCache::new(cache_config));
        
        Self {
            generator,
            cache,
        }
    }
    
    /// Generate embedding with caching
    pub async fn generate(
        &self,
        text: &str,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<VectorEmbedding> {
        // Try cache first
        if let Some(cached) = self.cache.get(text, model, embedding_type).await? {
            return Ok(cached);
        }
        
        // Generate new embedding
        let embedding = self.generator.generate(text, model, embedding_type).await
            .map_err(|e| VectorError::EmbeddingFailed(e.to_string()))?;
        
        // Cache the result
        self.cache.put(text, model, embedding_type, embedding.clone()).await?;
        
        Ok(embedding)
    }
    
    /// Generate batch with caching
    pub async fn generate_batch(
        &self,
        texts: Vec<String>,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<EmbeddingBatch> {
        let mut cached_embeddings = Vec::new();
        let mut uncached_texts = Vec::new();
        let mut uncached_indices = Vec::new();
        
        // Check cache for each text
        for (i, text) in texts.iter().enumerate() {
            if let Some(cached) = self.cache.get(text, model, embedding_type).await? {
                cached_embeddings.push((i, cached));
            } else {
                uncached_texts.push(text.clone());
                uncached_indices.push(i);
            }
        }
        
        // Generate uncached embeddings
        let mut new_batch = if !uncached_texts.is_empty() {
            self.generator.generate_batch(uncached_texts, model, embedding_type).await
                .map_err(|e| VectorError::EmbeddingFailed(e.to_string()))?
        } else {
            EmbeddingBatch {
                embeddings: Vec::new(),
                batch_metadata: BatchMetadata {
                    batch_id: uuid::Uuid::new_v4().to_string(),
                    total_processing_time_ms: 0,
                    avg_processing_time_ms: 0.0,
                    batch_size: 0,
                    model: model.to_string(),
                    started_at: Utc::now(),
                    completed_at: Utc::now(),
                },
            }
        };
        
        // Cache new embeddings
        for (i, embedding) in new_batch.embeddings.iter().enumerate() {
            let original_index = uncached_indices[i];
            let text = &texts[original_index];
            self.cache.put(text, model, embedding_type, embedding.clone()).await?;
        }
        
        // Combine cached and new embeddings in original order
        let mut all_embeddings = vec![None; texts.len()];
        
        for (index, embedding) in cached_embeddings {
            all_embeddings[index] = Some(embedding);
        }
        
        for (i, embedding) in new_batch.embeddings.into_iter().enumerate() {
            let original_index = uncached_indices[i];
            all_embeddings[original_index] = Some(embedding);
        }
        
        let final_embeddings: Vec<VectorEmbedding> = all_embeddings
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| VectorError::CacheFailed("Failed to reconstruct batch".to_string()))?;
        
        // Update batch metadata
        new_batch.embeddings = final_embeddings;
        new_batch.batch_metadata.batch_size = texts.len();
        
        Ok(new_batch)
    }
    
    /// Get cache statistics
    pub async fn cache_stats(&self) -> CacheStats {
        self.cache.get_stats().await
    }
    
    /// Cleanup expired cache entries
    pub async fn cleanup_cache(&self) -> VectorResult<usize> {
        self.cache.cleanup_expired().await
    }
    
    /// Get supported models from underlying generator
    pub async fn get_supported_models(&self, provider_name: &str) -> VectorResult<Vec<super::models::ModelConfig>> {
        self.generator.supported_models(provider_name).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_cache_put_get() {
        let config = CacheConfig::default();
        let cache = EmbeddingCache::new(config);
        
        let embedding = VectorEmbedding {
            id: "test-id".to_string(),
            vector: vec![1.0, 2.0, 3.0],
            model: "test-model".to_string(),
            embedding_type: "text".to_string(),
            source_text: "test text".to_string(),
            created_at: Utc::now(),
            dimensions: 3,
            metadata: None,
        };
        
        // Put embedding in cache
        cache.put("test text", "test-model", "text", embedding.clone()).await.unwrap();
        
        // Get embedding from cache
        let cached = cache.get("test text", "test-model", "text").await.unwrap();
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().vector, embedding.vector);
        
        // Try different text (should miss)
        let missed = cache.get("different text", "test-model", "text").await.unwrap();
        assert!(missed.is_none());
    }
    
    #[tokio::test]
    async fn test_cache_stats() {
        let config = CacheConfig::default();
        let cache = EmbeddingCache::new(config);
        
        let embedding = VectorEmbedding {
            id: "test-id".to_string(),
            vector: vec![1.0, 2.0, 3.0],
            model: "test-model".to_string(),
            embedding_type: "text".to_string(),
            source_text: "test text".to_string(),
            created_at: Utc::now(),
            dimensions: 3,
            metadata: None,
        };
        
        // Initially no hits or misses
        let stats = cache.get_stats().await;
        assert_eq!(stats.hits, 0);
        assert_eq!(stats.misses, 0);
        
        // Miss
        cache.get("test text", "test-model", "text").await.unwrap();
        let stats = cache.get_stats().await;
        assert_eq!(stats.misses, 1);
        
        // Put and hit
        cache.put("test text", "test-model", "text", embedding).await.unwrap();
        cache.get("test text", "test-model", "text").await.unwrap();
        let stats = cache.get_stats().await;
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hit_rate, 0.5);
    }
}