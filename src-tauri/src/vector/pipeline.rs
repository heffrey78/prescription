//! Main vector pipeline that orchestrates all components

use super::{
    VectorError, VectorResult,
    models::*,
    embedding::{EmbeddingGenerator, OllamaEmbeddingProvider},
    storage::{VectorStorage},
    similarity::{SimilaritySearchEngine, OptimizedSimilarityComputer},
    cache::{CachedEmbeddingGenerator, CacheConfig},
};
use crate::{ai::AIService, database::DatabasePool};
use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::Utc;

/// Pipeline configuration
#[derive(Debug, Clone)]
pub struct PipelineConfig {
    /// Cache configuration
    pub cache_config: CacheConfig,
    
    /// Default embedding model
    pub default_model: String,
    
    /// Default similarity metric
    pub default_metric: SimilarityMetric,
    
    /// Enable parallel processing
    pub enable_parallel: bool,
    
    /// Batch size for processing
    pub batch_size: usize,
    
    /// Enable performance monitoring
    pub enable_metrics: bool,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            cache_config: CacheConfig::default(),
            default_model: "nomic-embed-text".to_string(),
            default_metric: SimilarityMetric::Cosine,
            enable_parallel: true,
            batch_size: 32,
            enable_metrics: true,
        }
    }
}

/// Main vector processing pipeline
pub struct VectorPipeline {
    /// Embedding generation (with caching)
    embedding_generator: Arc<CachedEmbeddingGenerator>,
    
    /// Vector storage
    storage: Arc<VectorStorage>,
    
    /// Similarity search engine
    search_engine: Arc<SimilaritySearchEngine>,
    
    /// Pipeline configuration
    config: PipelineConfig,
    
    /// Performance metrics
    metrics: Arc<RwLock<PipelineMetrics>>,
}

impl VectorPipeline {
    /// Create new vector pipeline
    pub async fn new(
        ai_service: Arc<AIService>,
        database_pool: DatabasePool,
        config: PipelineConfig,
    ) -> VectorResult<Self> {
        // Set up embedding generation
        let mut embedding_generator = EmbeddingGenerator::new();
        let ollama_provider = OllamaEmbeddingProvider::new(ai_service).await?;
        embedding_generator.add_provider("ollama".to_string(), Arc::new(ollama_provider));
        
        let cached_generator = Arc::new(CachedEmbeddingGenerator::new(
            Arc::new(embedding_generator),
            config.cache_config.clone(),
        ));
        
        // Set up storage
        let storage = Arc::new(VectorStorage::new_sqlite(database_pool));
        
        // Set up similarity search
        let similarity_computer = Arc::new(OptimizedSimilarityComputer::new());
        let search_engine = Arc::new(SimilaritySearchEngine::new(similarity_computer));
        
        Ok(Self {
            embedding_generator: cached_generator,
            storage,
            search_engine,
            config,
            metrics: Arc::new(RwLock::new(PipelineMetrics::default())),
        })
    }
    
    /// Process text and store embedding
    pub async fn process_text(
        &self,
        entry_id: &str,
        text: &str,
        embedding_type: &str,
    ) -> VectorResult<VectorEmbedding> {
        let start_time = std::time::Instant::now();
        
        // Generate embedding
        let mut embedding = self.embedding_generator
            .generate(text, &self.config.default_model, embedding_type)
            .await?;
        
        // Set proper ID format: entry_id:embedding_type
        embedding.id = format!("{}:{}", entry_id, embedding_type);
        
        // Store embedding
        self.storage.store(&embedding).await?;
        
        // Update metrics
        if self.config.enable_metrics {
            let elapsed = start_time.elapsed().as_millis() as u64;
            let mut metrics = self.metrics.write().await;
            metrics.total_processed += 1;
            metrics.total_time_ms += elapsed;
            metrics.avg_time_per_embedding_ms = 
                metrics.total_time_ms as f32 / metrics.total_processed as f32;
        }
        
        Ok(embedding)
    }
    
    /// Process batch of texts
    pub async fn process_batch(
        &self,
        entries: Vec<(String, String, String)>, // (entry_id, text, embedding_type)
    ) -> VectorResult<EmbeddingBatch> {
        let start_time = std::time::Instant::now();
        
        if entries.is_empty() {
            return Err(VectorError::InvalidVector("Empty batch".to_string()));
        }
        
        // Group by model and type for efficient batching
        let mut grouped: std::collections::HashMap<(String, String), Vec<(String, String)>> = 
            std::collections::HashMap::new();
        
        for (entry_id, text, embedding_type) in entries {
            let key = (self.config.default_model.clone(), embedding_type);
            grouped.entry(key).or_default().push((entry_id, text));
        }
        
        let mut all_embeddings = Vec::new();
        
        // Process each group
        for ((model, embedding_type), entries) in grouped {
            let texts: Vec<String> = entries.iter().map(|(_, text)| text.clone()).collect();
            let entry_ids: Vec<String> = entries.iter().map(|(id, _)| id.clone()).collect();
            
            // Generate batch
            let mut batch = self.embedding_generator
                .generate_batch(texts, &model, &embedding_type)
                .await?;
            
            // Set proper IDs and store
            for (i, embedding) in batch.embeddings.iter_mut().enumerate() {
                embedding.id = format!("{}:{}", entry_ids[i], embedding_type);
            }
            
            // Store batch
            self.storage.store_batch(&batch).await?;
            
            all_embeddings.extend(batch.embeddings);
        }
        
        // Create combined batch metadata
        let elapsed = start_time.elapsed().as_millis() as u64;
        let batch_size = all_embeddings.len();
        
        let combined_batch = EmbeddingBatch {
            embeddings: all_embeddings,
            batch_metadata: BatchMetadata {
                batch_id: uuid::Uuid::new_v4().to_string(),
                total_processing_time_ms: elapsed,
                avg_processing_time_ms: elapsed as f32 / batch_size as f32,
                batch_size,
                model: self.config.default_model.clone(),
                started_at: Utc::now() - chrono::Duration::milliseconds(elapsed as i64),
                completed_at: Utc::now(),
            },
        };
        
        // Update metrics
        if self.config.enable_metrics {
            let mut metrics = self.metrics.write().await;
            metrics.total_processed += batch_size as u64;
            metrics.total_time_ms += elapsed;
            metrics.avg_time_per_embedding_ms = 
                metrics.total_time_ms as f32 / metrics.total_processed as f32;
        }
        
        Ok(combined_batch)
    }
    
    /// Search for similar content
    pub async fn search_similar(
        &self,
        query_text: &str,
        limit: usize,
        threshold: f32,
        filters: Option<VectorFilters>,
    ) -> VectorResult<Vec<VectorSearchResult>> {
        // Generate query embedding
        let query_embedding = self.embedding_generator
            .generate(query_text, &self.config.default_model, "query")
            .await?;
        
        // Create search query
        let vector_query = VectorQuery {
            vector: query_embedding.vector,
            limit,
            threshold,
            metric: self.config.default_metric,
            filters,
        };
        
        // Perform search
        self.storage.search(&vector_query).await
    }
    
    /// Get embedding for entry
    pub async fn get_embedding(
        &self,
        entry_id: &str,
        embedding_type: &str,
    ) -> VectorResult<Option<VectorEmbedding>> {
        let id = format!("{}:{}", entry_id, embedding_type);
        self.storage.get(&id).await
    }
    
    /// Delete embeddings for entry
    pub async fn delete_embeddings(&self, entry_id: &str) -> VectorResult<usize> {
        self.storage.delete_embeddings_for_entry(entry_id).await
    }
    
    /// Update embedding for entry
    pub async fn update_embedding(
        &self,
        entry_id: &str,
        text: &str,
        embedding_type: &str,
    ) -> VectorResult<VectorEmbedding> {
        // Delete old embedding if it exists
        let old_id = format!("{}:{}", entry_id, embedding_type);
        self.storage.delete_embedding(&old_id).await?;
        
        // Generate and store new embedding
        self.process_text(entry_id, text, embedding_type).await
    }
    
    /// Get pipeline statistics
    pub async fn get_stats(&self) -> VectorResult<PipelineStats> {
        let metrics = self.metrics.read().await.clone();
        let cache_stats = self.embedding_generator.cache_stats().await;
        let storage_stats = self.storage.stats().await?;
        
        Ok(PipelineStats {
            processing_metrics: metrics,
            cache_stats,
            storage_stats,
        })
    }
    
    /// Cleanup expired cache entries
    pub async fn cleanup_cache(&self) -> VectorResult<usize> {
        self.embedding_generator.cleanup_cache().await
    }
    
    /// Optimize storage
    pub async fn optimize_storage(&self) -> VectorResult<()> {
        self.storage.optimize().await
    }
    
    /// Validate vector dimensions for consistency
    pub fn validate_dimensions(&self, vector: &[f32], expected_model: &str) -> VectorResult<()> {
        // This is a simplified validation - in practice, you'd check against model config
        if vector.is_empty() {
            return Err(VectorError::InvalidVector("Empty vector".to_string()));
        }
        
        for (i, &val) in vector.iter().enumerate() {
            if !val.is_finite() {
                return Err(VectorError::InvalidVector(
                    format!("Non-finite value at index {}: {}", i, val)
                ));
            }
        }
        
        Ok(())
    }
    
    /// Get supported models
    pub async fn get_supported_models(&self) -> VectorResult<Vec<ModelConfig>> {
        self.embedding_generator.get_supported_models("ollama").await
    }
    
    /// Set default model
    pub fn set_default_model(&mut self, model: String) {
        self.config.default_model = model;
    }
    
    /// Get current configuration
    pub fn get_config(&self) -> &PipelineConfig {
        &self.config
    }
}

/// Combined pipeline statistics
#[derive(Debug, Clone)]
pub struct PipelineStats {
    pub processing_metrics: PipelineMetrics,
    pub cache_stats: super::cache::CacheStats,
    pub storage_stats: super::storage::StorageStats,
}

/// Pipeline builder for easy configuration
pub struct PipelineBuilder {
    config: PipelineConfig,
}

impl PipelineBuilder {
    /// Create new pipeline builder
    pub fn new() -> Self {
        Self {
            config: PipelineConfig::default(),
        }
    }
    
    /// Set default model
    pub fn with_default_model(mut self, model: String) -> Self {
        self.config.default_model = model;
        self
    }
    
    /// Set similarity metric
    pub fn with_similarity_metric(mut self, metric: SimilarityMetric) -> Self {
        self.config.default_metric = metric;
        self
    }
    
    /// Set cache configuration
    pub fn with_cache_config(mut self, cache_config: CacheConfig) -> Self {
        self.config.cache_config = cache_config;
        self
    }
    
    /// Enable/disable parallel processing
    pub fn with_parallel_processing(mut self, enable: bool) -> Self {
        self.config.enable_parallel = enable;
        self
    }
    
    /// Set batch size
    pub fn with_batch_size(mut self, size: usize) -> Self {
        self.config.batch_size = size;
        self
    }
    
    /// Enable/disable metrics
    pub fn with_metrics(mut self, enable: bool) -> Self {
        self.config.enable_metrics = enable;
        self
    }
    
    /// Build the pipeline
    pub async fn build(
        self,
        ai_service: Arc<AIService>,
        database_pool: DatabasePool,
    ) -> VectorResult<VectorPipeline> {
        VectorPipeline::new(ai_service, database_pool, self.config).await
    }
}

impl Default for PipelineBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    // Note: These would be integration tests requiring actual AI service and database
    // For unit tests, we'd need to mock these dependencies
    
    #[test]
    fn test_pipeline_config_default() {
        let config = PipelineConfig::default();
        assert_eq!(config.default_model, "nomic-embed-text");
        assert_eq!(config.default_metric, SimilarityMetric::Cosine);
        assert!(config.enable_parallel);
        assert_eq!(config.batch_size, 32);
    }
    
    #[test]
    fn test_pipeline_builder() {
        let builder = PipelineBuilder::new()
            .with_default_model("custom-model".to_string())
            .with_similarity_metric(SimilarityMetric::Euclidean)
            .with_batch_size(64)
            .with_parallel_processing(false);
        
        assert_eq!(builder.config.default_model, "custom-model");
        assert_eq!(builder.config.default_metric, SimilarityMetric::Euclidean);
        assert_eq!(builder.config.batch_size, 64);
        assert!(!builder.config.enable_parallel);
    }
}