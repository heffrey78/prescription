//! AI integration module for Prescription
//! 
//! Provides local AI processing capabilities using Ollama
//! with circuit breaker patterns for resilience.

pub mod client;
pub mod models;
pub mod service;

pub use client::OllamaClient;
pub use models::*;
pub use service::AIService;

use async_trait::async_trait;
use std::error::Error;
use std::fmt;

/// AI service errors
#[derive(Debug)]
pub enum AIError {
    ServiceUnavailable(String),
    ModelNotFound(String),
    InvalidInput(String),
    NetworkError(String),
    ParseError(String),
}

impl fmt::Display for AIError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AIError::ServiceUnavailable(msg) => write!(f, "AI service unavailable: {}", msg),
            AIError::ModelNotFound(msg) => write!(f, "Model not found: {}", msg),
            AIError::InvalidInput(msg) => write!(f, "Invalid input: {}", msg),
            AIError::NetworkError(msg) => write!(f, "Network error: {}", msg),
            AIError::ParseError(msg) => write!(f, "Parse error: {}", msg),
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