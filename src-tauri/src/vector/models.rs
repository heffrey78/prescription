//! Core data models for the vector pipeline

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Vector embedding with metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorEmbedding {
    /// Unique identifier for this embedding
    pub id: String,
    
    /// The vector data
    pub vector: Vec<f32>,
    
    /// Model used to generate this embedding
    pub model: String,
    
    /// Embedding type (e.g., "text", "title", "full")
    pub embedding_type: String,
    
    /// Original text that was embedded
    pub source_text: String,
    
    /// Creation timestamp
    pub created_at: DateTime<Utc>,
    
    /// Vector dimensions
    pub dimensions: usize,
    
    /// Optional metadata
    pub metadata: Option<EmbeddingMetadata>,
}

/// Additional metadata for embeddings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingMetadata {
    /// Text language detected
    pub language: Option<String>,
    
    /// Text length in tokens
    pub token_count: Option<usize>,
    
    /// Processing time in milliseconds
    pub processing_time_ms: Option<u64>,
    
    /// Model version or configuration
    pub model_version: Option<String>,
    
    /// Quality score (0.0-1.0)
    pub quality_score: Option<f32>,
}

/// Batch of embeddings for efficient processing
#[derive(Debug, Clone)]
pub struct EmbeddingBatch {
    /// List of embeddings in this batch
    pub embeddings: Vec<VectorEmbedding>,
    
    /// Batch processing metadata
    pub batch_metadata: BatchMetadata,
}

/// Metadata for batch processing
#[derive(Debug, Clone)]
pub struct BatchMetadata {
    /// Batch unique identifier
    pub batch_id: String,
    
    /// Total processing time for the batch
    pub total_processing_time_ms: u64,
    
    /// Average processing time per embedding
    pub avg_processing_time_ms: f32,
    
    /// Batch size
    pub batch_size: usize,
    
    /// Model used for the entire batch
    pub model: String,
    
    /// Timestamp when batch processing started
    pub started_at: DateTime<Utc>,
    
    /// Timestamp when batch processing completed
    pub completed_at: DateTime<Utc>,
}

/// Vector search query with parameters
#[derive(Debug, Clone)]
pub struct VectorQuery {
    /// Query vector
    pub vector: Vec<f32>,
    
    /// Maximum number of results
    pub limit: usize,
    
    /// Minimum similarity threshold
    pub threshold: f32,
    
    /// Similarity metric to use
    pub metric: SimilarityMetric,
    
    /// Optional filters
    pub filters: Option<VectorFilters>,
}

/// Filters for vector search
#[derive(Debug, Clone)]
pub struct VectorFilters {
    /// Filter by embedding type
    pub embedding_types: Option<Vec<String>>,
    
    /// Filter by model
    pub models: Option<Vec<String>>,
    
    /// Filter by creation date range
    pub date_range: Option<DateRange>,
    
    /// Filter by minimum quality score
    pub min_quality: Option<f32>,
    
    /// Filter by dimension range
    pub dimension_range: Option<(usize, usize)>,
}

/// Date range filter
#[derive(Debug, Clone)]
pub struct DateRange {
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
}

/// Vector search result with similarity score
#[derive(Debug, Clone)]
pub struct VectorSearchResult {
    /// The matching embedding
    pub embedding: VectorEmbedding,
    
    /// Similarity score (0.0-1.0, higher is better)
    pub similarity: f32,
    
    /// Distance score (lower is better)
    pub distance: f32,
    
    /// Rank in results (1-based)
    pub rank: usize,
}

/// Similarity metrics supported by the pipeline
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimilarityMetric {
    /// Cosine similarity (default for most text embeddings)
    Cosine,
    /// Euclidean (L2) distance
    Euclidean,
    /// Manhattan (L1) distance
    Manhattan,
    /// Dot product similarity
    DotProduct,
    /// Angular distance
    Angular,
}

impl Default for SimilarityMetric {
    fn default() -> Self {
        SimilarityMetric::Cosine
    }
}

impl std::fmt::Display for SimilarityMetric {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SimilarityMetric::Cosine => write!(f, "cosine"),
            SimilarityMetric::Euclidean => write!(f, "euclidean"),
            SimilarityMetric::Manhattan => write!(f, "manhattan"),
            SimilarityMetric::DotProduct => write!(f, "dot_product"),
            SimilarityMetric::Angular => write!(f, "angular"),
        }
    }
}

/// Model configuration for embedding generation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    /// Model identifier
    pub model_id: String,
    
    /// Expected output dimensions
    pub dimensions: usize,
    
    /// Maximum input token length
    pub max_tokens: Option<usize>,
    
    /// Model type (e.g., "text", "multimodal")
    pub model_type: String,
    
    /// Additional model-specific parameters
    pub parameters: std::collections::HashMap<String, serde_json::Value>,
}

/// Pipeline performance metrics
#[derive(Debug, Clone)]
pub struct PipelineMetrics {
    /// Total embeddings processed
    pub total_processed: u64,
    
    /// Total processing time in milliseconds
    pub total_time_ms: u64,
    
    /// Average processing time per embedding
    pub avg_time_per_embedding_ms: f32,
    
    /// Cache hit rate (0.0-1.0)
    pub cache_hit_rate: f32,
    
    /// Error rate (0.0-1.0)
    pub error_rate: f32,
    
    /// Current throughput (embeddings per second)
    pub throughput_eps: f32,
    
    /// Memory usage in MB
    pub memory_usage_mb: f32,
}

impl Default for PipelineMetrics {
    fn default() -> Self {
        Self {
            total_processed: 0,
            total_time_ms: 0,
            avg_time_per_embedding_ms: 0.0,
            cache_hit_rate: 0.0,
            error_rate: 0.0,
            throughput_eps: 0.0,
            memory_usage_mb: 0.0,
        }
    }
}