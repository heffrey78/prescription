//! AI integration module for Prescription
//! 
//! Provides local AI processing capabilities using Ollama
//! with circuit breaker patterns for resilience.

pub mod client;
pub mod models;
pub mod service;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod circuit_breaker_test;

pub use client::OllamaClient;
pub use models::*;
pub use service::AIService;

use async_trait::async_trait;
use std::error::Error;
use std::fmt;

/// AI service errors with classification for retry strategies
#[derive(Debug, Clone)]
pub enum AIError {
    ServiceUnavailable(String),
    ModelNotFound(String),
    InvalidInput(String),
    NetworkError(String),
    ParseError(String),
    Timeout(String),
    RateLimited(String),
    InsufficientResources(String),
}

impl AIError {
    /// Check if error is retryable
    pub fn is_retryable(&self) -> bool {
        match self {
            AIError::ServiceUnavailable(_) => true,
            AIError::NetworkError(_) => true,
            AIError::Timeout(_) => true,
            AIError::RateLimited(_) => true,
            AIError::InsufficientResources(_) => true,
            AIError::ModelNotFound(_) => false,  // Don't retry model not found
            AIError::InvalidInput(_) => false,   // Don't retry invalid input
            AIError::ParseError(_) => false,     // Don't retry parse errors
        }
    }

    /// Check if error indicates permanent failure
    pub fn is_permanent(&self) -> bool {
        match self {
            AIError::ModelNotFound(_) => true,
            AIError::InvalidInput(_) => true,
            _ => false,
        }
    }

    /// Get retry delay hint in seconds
    pub fn retry_delay_hint(&self) -> Option<u64> {
        match self {
            AIError::RateLimited(_) => Some(30),     // Wait longer for rate limits
            AIError::ServiceUnavailable(_) => Some(5),
            AIError::NetworkError(_) => Some(2),
            AIError::Timeout(_) => Some(1),
            AIError::InsufficientResources(_) => Some(10),
            _ => None,
        }
    }
}

impl fmt::Display for AIError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AIError::ServiceUnavailable(msg) => write!(f, "AI service unavailable: {}", msg),
            AIError::ModelNotFound(msg) => write!(f, "Model not found: {}", msg),
            AIError::InvalidInput(msg) => write!(f, "Invalid input: {}", msg),
            AIError::NetworkError(msg) => write!(f, "Network error: {}", msg),
            AIError::ParseError(msg) => write!(f, "Parse error: {}", msg),
            AIError::Timeout(msg) => write!(f, "Request timeout: {}", msg),
            AIError::RateLimited(msg) => write!(f, "Rate limited: {}", msg),
            AIError::InsufficientResources(msg) => write!(f, "Insufficient resources: {}", msg),
        }
    }
}

impl Error for AIError {}

/// AI provider trait for different backends
#[async_trait]
pub trait AIProvider {
    /// Check if the AI service is available
    async fn health_check(&self) -> Result<bool, AIError>;
    
    /// List available models
    async fn list_models(&self) -> Result<Vec<ModelInfo>, AIError>;
    
    /// Generate embeddings for text
    async fn generate_embeddings(
        &self,
        model: &str,
        texts: Vec<String>,
    ) -> Result<Vec<Vec<f32>>, AIError>;
    
    /// Generate chat completion
    async fn chat_completion(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
        options: Option<ChatOptions>,
    ) -> Result<ChatResponse, AIError>;
    
    /// Stream chat completion
    async fn stream_chat(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
        options: Option<ChatOptions>,
    ) -> Result<Box<dyn futures::Stream<Item = Result<String, AIError>> + Send + Unpin>, AIError>;
}