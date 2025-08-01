//! Modular vector embedding pipeline for Prescription
//! 
//! This module provides a flexible, extensible vector processing system that supports
//! different embedding models, similarity algorithms, and storage backends.

pub mod embedding;
pub mod storage;
pub mod similarity;
pub mod pipeline;
pub mod cache;
pub mod models;

pub use pipeline::{VectorPipeline, PipelineConfig};
pub use models::*;

use thiserror::Error;

/// Vector processing errors
#[derive(Error, Debug, Clone)]
pub enum VectorError {
    #[error("Embedding generation failed: {0}")]
    EmbeddingFailed(String),
    
    #[error("Storage operation failed: {0}")]
    StorageFailed(String),
    
    #[error("Similarity computation failed: {0}")]
    SimilarityFailed(String),
    
    #[error("Vector dimension mismatch: expected {expected}, got {actual}")]
    DimensionMismatch { expected: usize, actual: usize },
    
    #[error("Invalid vector data: {0}")]
    InvalidVector(String),
    
    #[error("Cache operation failed: {0}")]
    CacheFailed(String),
    
    #[error("Configuration error: {0}")]
    ConfigError(String),
    
    #[error("Model not found: {0}")]
    ModelNotFound(String),
    
    #[error("Batch processing failed: {0}")]
    BatchFailed(String),
}

impl From<VectorError> for crate::search::SearchError {
    fn from(err: VectorError) -> Self {
        crate::search::SearchError::VectorError(err.to_string())
    }
}

/// Result type for vector operations
pub type VectorResult<T> = Result<T, VectorError>;

/// Common vector operations trait
pub trait VectorOps {
    /// Calculate L2 (Euclidean) distance
    fn l2_distance(a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() {
            return f32::INFINITY;
        }
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f32>()
            .sqrt()
    }
    
    /// Calculate dot product
    fn dot_product(a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() {
            return 0.0;
        }
        a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
    }
    
    /// Calculate vector magnitude
    fn magnitude(vector: &[f32]) -> f32 {
        vector.iter().map(|x| x * x).sum::<f32>().sqrt()
    }
    
    /// Normalize vector to unit length
    fn normalize(vector: &mut [f32]) {
        let mag = Self::magnitude(vector);
        if mag > 0.0 {
            for x in vector.iter_mut() {
                *x /= mag;
            }
        }
    }
}

/// Vector statistics and metadata
#[derive(Debug, Clone)]
pub struct VectorStats {
    pub dimensions: usize,
    pub magnitude: f32,
    pub min_component: f32,
    pub max_component: f32,
    pub mean_component: f32,
    pub std_dev: f32,
}

impl VectorStats {
    pub fn from_vector(vector: &[f32]) -> Self {
        let dimensions = vector.len();
        let magnitude = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
        let min_component = vector.iter().copied().fold(f32::INFINITY, f32::min);
        let max_component = vector.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mean_component = vector.iter().sum::<f32>() / dimensions as f32;
        
        let variance = vector.iter()
            .map(|x| (x - mean_component).powi(2))
            .sum::<f32>() / dimensions as f32;
        let std_dev = variance.sqrt();
        
        Self {
            dimensions,
            magnitude,
            min_component,
            max_component,
            mean_component,
            std_dev,
        }
    }
}