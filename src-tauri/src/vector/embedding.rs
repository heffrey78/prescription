//! Modular embedding generation layer with support for multiple providers

use super::{VectorError, VectorResult, models::*};
use crate::ai::{AIService, AIError};
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

/// Trait for embedding generation providers
#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    /// Get provider name
    fn name(&self) -> &str;
    
    /// Get supported models
    async fn supported_models(&self) -> VectorResult<Vec<ModelConfig>>;
    
    /// Generate single embedding
    async fn generate_embedding(
        &self,
        text: &str,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<VectorEmbedding>;
    
    /// Generate batch of embeddings (default implementation)
    async fn generate_batch(
        &self,
        texts: Vec<String>,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<EmbeddingBatch> {
        let batch_id = Uuid::new_v4().to_string();
        let started_at = Utc::now();
        
        let mut embeddings = Vec::new();
        let mut total_time = 0u64;
        
        for text in texts {
            let start = std::time::Instant::now();
            let embedding = self.generate_embedding(&text, model, embedding_type).await?;
            let elapsed = start.elapsed().as_millis() as u64;
            total_time += elapsed;
            embeddings.push(embedding);
        }
        
        let completed_at = Utc::now();
        let batch_size = embeddings.len();
        let avg_time = if batch_size > 0 {
            total_time as f32 / batch_size as f32
        } else {
            0.0
        };
        
        Ok(EmbeddingBatch {
            embeddings,
            batch_metadata: BatchMetadata {
                batch_id,
                total_processing_time_ms: total_time,
                avg_processing_time_ms: avg_time,
                batch_size,
                model: model.to_string(),
                started_at,
                completed_at,
            },
        })
    }
    
    /// Validate vector dimensions for this provider
    fn validate_dimensions(&self, vector: &[f32], expected_model: &str) -> VectorResult<()>;
    
    /// Get model configuration
    async fn get_model_config(&self, model: &str) -> VectorResult<ModelConfig>;
}

/// Ollama-based embedding provider
pub struct OllamaEmbeddingProvider {
    ai_service: Arc<AIService>,
    model_configs: Arc<RwLock<HashMap<String, ModelConfig>>>,
}

impl OllamaEmbeddingProvider {
    /// Create new Ollama provider
    pub async fn new(ai_service: Arc<AIService>) -> VectorResult<Self> {
        let provider = Self {
            ai_service,
            model_configs: Arc::new(RwLock::new(HashMap::new())),
        };
        
        // Initialize model configurations
        provider.refresh_model_configs().await?;
        
        Ok(provider)
    }
    
    /// Refresh available model configurations
    async fn refresh_model_configs(&self) -> VectorResult<()> {
        let models = self.ai_service.list_models().await
            .map_err(|e| VectorError::EmbeddingFailed(format!("Failed to list models: {}", e)))?;
        
        let mut configs = self.model_configs.write().await;
        configs.clear();
        
        for model in models {
            // Infer dimensions based on model name (this is a heuristic)
            let dimensions = self.infer_model_dimensions(&model.name);
            
            let config = ModelConfig {
                model_id: model.name.clone(),
                dimensions,
                max_tokens: Some(8192), // Default max tokens
                model_type: "text".to_string(),
                parameters: HashMap::new(),
            };
            
            configs.insert(model.name, config);
        }
        
        Ok(())
    }
    
    /// Infer embedding dimensions based on model name
    fn infer_model_dimensions(&self, model_name: &str) -> usize {
        // Common embedding model dimensions
        if model_name.contains("nomic-embed") {
            768
        } else if model_name.contains("all-minilm") {
            384
        } else if model_name.contains("e5-large") {
            1024
        } else if model_name.contains("bge-large") {
            1024
        } else if model_name.contains("bge-base") {
            768
        } else if model_name.contains("bge-small") {
            384
        } else {
            // Default fallback
            768
        }
    }
}

#[async_trait]
impl EmbeddingProvider for OllamaEmbeddingProvider {
    fn name(&self) -> &str {
        "ollama"
    }
    
    async fn supported_models(&self) -> VectorResult<Vec<ModelConfig>> {
        let configs = self.model_configs.read().await;
        Ok(configs.values().cloned().collect())
    }
    
    async fn generate_embedding(
        &self,
        text: &str,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<VectorEmbedding> {
        let start_time = std::time::Instant::now();
        
        // Generate embedding using AI service
        let vectors = self.ai_service
            .generate_embeddings(vec![text.to_string()])
            .await
            .map_err(|e| match e {
                AIError::ServiceUnavailable(msg) => VectorError::EmbeddingFailed(format!("Service unavailable: {}", msg)),
                AIError::ModelNotFound(msg) => VectorError::ModelNotFound(msg),
                AIError::InvalidInput(msg) => VectorError::InvalidVector(msg),
                _ => VectorError::EmbeddingFailed(e.to_string()),
            })?;
        
        let vector = vectors.into_iter().next()
            .ok_or_else(|| VectorError::EmbeddingFailed("No embedding generated".to_string()))?;
        
        let processing_time = start_time.elapsed().as_millis() as u64;
        let dimensions = vector.len();
        
        // Validate dimensions
        self.validate_dimensions(&vector, model)?;
        
        let embedding = VectorEmbedding {
            id: Uuid::new_v4().to_string(),
            vector,
            model: model.to_string(),
            embedding_type: embedding_type.to_string(),
            source_text: text.to_string(),
            created_at: Utc::now(),
            dimensions,
            metadata: Some(EmbeddingMetadata {
                language: None, // Could add language detection
                token_count: Some(text.split_whitespace().count()),
                processing_time_ms: Some(processing_time),
                model_version: None,
                quality_score: None, // Could add quality assessment
            }),
        };
        
        Ok(embedding)
    }
    
    async fn generate_batch(
        &self,
        texts: Vec<String>,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<EmbeddingBatch> {
        let batch_id = Uuid::new_v4().to_string();
        let started_at = Utc::now();
        let batch_size = texts.len();
        
        // Use AI service batch processing
        let start_time = std::time::Instant::now();
        let vectors = self.ai_service
            .generate_embeddings(texts.clone())
            .await
            .map_err(|e| VectorError::EmbeddingFailed(e.to_string()))?;
        
        let total_processing_time = start_time.elapsed().as_millis() as u64;
        let completed_at = Utc::now();
        
        if vectors.len() != texts.len() {
            return Err(VectorError::BatchFailed(
                format!("Batch size mismatch: expected {}, got {}", texts.len(), vectors.len())
            ));
        }
        
        let mut embeddings = Vec::new();
        
        for (i, (text, vector)) in texts.iter().zip(vectors.into_iter()).enumerate() {
            // Validate dimensions
            self.validate_dimensions(&vector, model)?;
            
            let dimensions = vector.len();
            let per_item_time = total_processing_time / batch_size as u64;
            
            let embedding = VectorEmbedding {
                id: Uuid::new_v4().to_string(),
                vector,
                model: model.to_string(),
                embedding_type: embedding_type.to_string(),
                source_text: text.clone(),
                created_at: started_at,
                dimensions,
                metadata: Some(EmbeddingMetadata {
                    language: None,
                    token_count: Some(texts.get(i).map_or(0, |t| t.split_whitespace().count())),
                    processing_time_ms: Some(per_item_time),
                    model_version: None,
                    quality_score: None,
                }),
            };
            
            embeddings.push(embedding);
        }
        
        let avg_processing_time = total_processing_time as f32 / batch_size as f32;
        
        Ok(EmbeddingBatch {
            embeddings,
            batch_metadata: BatchMetadata {
                batch_id,
                total_processing_time_ms: total_processing_time,
                avg_processing_time_ms: avg_processing_time,
                batch_size,
                model: model.to_string(),
                started_at,
                completed_at,
            },
        })
    }
    
    fn validate_dimensions(&self, vector: &[f32], expected_model: &str) -> VectorResult<()> {
        // Get expected dimensions for this model
        let expected_dims = self.infer_model_dimensions(expected_model);
        
        if vector.len() != expected_dims {
            return Err(VectorError::DimensionMismatch {
                expected: expected_dims,
                actual: vector.len(),
            });
        }
        
        // Check for invalid values
        for (i, &val) in vector.iter().enumerate() {
            if !val.is_finite() {
                return Err(VectorError::InvalidVector(
                    format!("Non-finite value at index {}: {}", i, val)
                ));
            }
        }
        
        Ok(())
    }
    
    async fn get_model_config(&self, model: &str) -> VectorResult<ModelConfig> {
        let configs = self.model_configs.read().await;
        configs.get(model)
            .cloned()
            .ok_or_else(|| VectorError::ModelNotFound(model.to_string()))
    }
}

/// Main embedding generator that manages multiple providers
pub struct EmbeddingGenerator {
    providers: HashMap<String, Arc<dyn EmbeddingProvider>>,
    default_provider: String,
}

impl EmbeddingGenerator {
    /// Create new embedding generator
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
            default_provider: String::new(),
        }
    }
    
    /// Add an embedding provider
    pub fn add_provider(&mut self, name: String, provider: Arc<dyn EmbeddingProvider>) {
        if self.default_provider.is_empty() {
            self.default_provider = name.clone();
        }
        self.providers.insert(name, provider);
    }
    
    /// Set default provider
    pub fn set_default_provider(&mut self, name: String) -> VectorResult<()> {
        if !self.providers.contains_key(&name) {
            return Err(VectorError::ConfigError(format!("Provider {} not found", name)));
        }
        self.default_provider = name;
        Ok(())
    }
    
    /// Generate embedding using default provider
    pub async fn generate(
        &self,
        text: &str,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<VectorEmbedding> {
        self.generate_with_provider(&self.default_provider, text, model, embedding_type).await
    }
    
    /// Generate embedding using specific provider
    pub async fn generate_with_provider(
        &self,
        provider_name: &str,
        text: &str,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<VectorEmbedding> {
        let provider = self.providers.get(provider_name)
            .ok_or_else(|| VectorError::ConfigError(format!("Provider {} not found", provider_name)))?;
        
        provider.generate_embedding(text, model, embedding_type).await
    }
    
    /// Generate batch of embeddings
    pub async fn generate_batch(
        &self,
        texts: Vec<String>,
        model: &str,
        embedding_type: &str,
    ) -> VectorResult<EmbeddingBatch> {
        let provider = self.providers.get(&self.default_provider)
            .ok_or_else(|| VectorError::ConfigError("No default provider set".to_string()))?;
        
        provider.generate_batch(texts, model, embedding_type).await
    }
    
    /// List available providers
    pub fn list_providers(&self) -> Vec<String> {
        self.providers.keys().cloned().collect()
    }
    
    /// Get supported models for a provider
    pub async fn supported_models(&self, provider_name: &str) -> VectorResult<Vec<ModelConfig>> {
        let provider = self.providers.get(provider_name)
            .ok_or_else(|| VectorError::ConfigError(format!("Provider {} not found", provider_name)))?;
        
        provider.supported_models().await
    }
}

impl Default for EmbeddingGenerator {
    fn default() -> Self {
        Self::new()
    }
}