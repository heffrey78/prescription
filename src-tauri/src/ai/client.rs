//! Ollama HTTP client implementation

use super::{models::*, AIError, AIProvider};
use crate::privacy::{record_local_operation, DataOperation};
use async_trait::async_trait;
use reqwest::{Client, Response};
use serde_json::Value;
use std::time::Duration;
use tokio::time::timeout;

/// Ollama HTTP client
#[derive(Debug, Clone)]
pub struct OllamaClient {
    client: Client,
    base_url: String,
    timeout: Duration,
}

impl OllamaClient {
    /// Create new Ollama client
    pub fn new(base_url: Option<String>) -> Result<Self, AIError> {
        let base_url = base_url.unwrap_or_else(|| "http://localhost:11434".to_string());
        
        let client = Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .map_err(|e| AIError::NetworkError(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            client,
            base_url,
            timeout: Duration::from_secs(30),
        })
    }

    /// Set request timeout
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Make HTTP request with timeout
    async fn request(&self, method: reqwest::Method, endpoint: &str) -> Result<Response, AIError> {
        let url = format!("{}/api/{}", self.base_url, endpoint);
        
        let request_future = self.client.request(method, &url).send();
        
        let response = timeout(self.timeout, request_future)
            .await
            .map_err(|_| AIError::Timeout("Request timeout exceeded".to_string()))?
            .map_err(|e| {
                if e.is_timeout() {
                    AIError::Timeout(format!("HTTP timeout: {}", e))
                } else if e.is_connect() {
                    AIError::ServiceUnavailable(format!("Connection failed: {}", e))
                } else {
                    AIError::NetworkError(format!("HTTP request failed: {}", e))
                }
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await
                .unwrap_or_else(|_| "Unknown error".to_string());
            
            return Err(match status.as_u16() {
                404 => AIError::ServiceUnavailable("Ollama service not found".to_string()),
                500..=599 => AIError::ServiceUnavailable(format!("Server error: {}", error_text)),
                _ => AIError::NetworkError(format!("HTTP {}: {}", status, error_text)),
            });
        }

        Ok(response)
    }

    /// Make POST request with JSON body
    async fn post_json<T: serde::Serialize>(
        &self,
        endpoint: &str,
        body: &T,
    ) -> Result<Response, AIError> {
        let url = format!("{}/api/{}", self.base_url, endpoint);
        
        let request_future = self.client
            .post(&url)
            .json(body)
            .send();
        
        let response = timeout(self.timeout, request_future)
            .await
            .map_err(|_| AIError::Timeout("Request timeout exceeded".to_string()))?
            .map_err(|e| {
                if e.is_timeout() {
                    AIError::Timeout(format!("HTTP timeout: {}", e))
                } else if e.is_connect() {
                    AIError::ServiceUnavailable(format!("Connection failed: {}", e))
                } else {
                    AIError::NetworkError(format!("HTTP request failed: {}", e))
                }
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await
                .unwrap_or_else(|_| "Unknown error".to_string());
            
            return Err(match status.as_u16() {
                404 => AIError::ModelNotFound("Model or endpoint not found".to_string()),
                500..=599 => AIError::ServiceUnavailable(format!("Server error: {}", error_text)),
                _ => AIError::NetworkError(format!("HTTP {}: {}", status, error_text)),
            });
        }

        Ok(response)
    }
}

#[async_trait]
impl AIProvider for OllamaClient {
    async fn health_check(&self) -> Result<bool, AIError> {
        let start_time = std::time::Instant::now();
        
        let result = match self.request(reqwest::Method::GET, "tags").await {
            Ok(_) => Ok(true),
            Err(AIError::ServiceUnavailable(_)) => Ok(false),
            Err(AIError::NetworkError(_)) => Ok(false),
            Err(e) => Err(e),
        };
        
        // Record privacy operation
        let duration = start_time.elapsed().as_millis() as u64;
        let _ = record_local_operation(
            DataOperation::AIProcessing,
            "AI service health check (local Ollama)".to_string(),
            None,
            Some(duration),
        ).await;
        
        result
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, AIError> {
        let response = self.request(reqwest::Method::GET, "tags").await?;
        
        let models_response: OllamaModelsResponse = response
            .json()
            .await
            .map_err(|e| AIError::ParseError(format!("Failed to parse models response: {}", e)))?;

        Ok(models_response.models)
    }

    async fn generate_embeddings(
        &self,
        model: &str,
        texts: Vec<String>,
    ) -> Result<Vec<Vec<f32>>, AIError> {
        let start_time = std::time::Instant::now();
        let total_text_size = texts.iter().map(|t| t.len()).sum::<usize>() as u64;
        
        let mut embeddings = Vec::new();
        
        // Process each text individually (Ollama embeddings API handles one at a time)
        for text in texts {
            let request = EmbeddingRequest {
                model: model.to_string(),
                prompt: text,
                options: Some(EmbeddingOptions {
                    truncate: Some(true),
                }),
            };

            let response = self.post_json("embeddings", &request).await?;
            
            let embedding_response: EmbeddingResponse = response
                .json()
                .await
                .map_err(|e| AIError::ParseError(format!("Failed to parse embedding response: {}", e)))?;

            embeddings.push(embedding_response.embedding);
        }

        // Record privacy operation
        let duration = start_time.elapsed().as_millis() as u64;
        let _ = record_local_operation(
            DataOperation::EmbeddingGeneration,
            format!("Generated embeddings for {} texts using local Ollama ({})", embeddings.len(), model),
            Some(total_text_size),
            Some(duration),
        ).await;

        Ok(embeddings)
    }

    async fn chat_completion(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
        options: Option<ChatOptions>,
    ) -> Result<ChatResponse, AIError> {
        let start_time = std::time::Instant::now();
        let message_size = messages.iter().map(|m| m.content.len()).sum::<usize>() as u64;
        
        let request = OllamaChatRequest {
            model: model.to_string(),
            messages,
            stream: false,
            options: options.or_else(|| Some(ChatOptions::default())),
        };

        let response = self.post_json("chat", &request).await?;
        
        let ollama_response: OllamaChatResponse = response
            .json()
            .await
            .map_err(|e| AIError::ParseError(format!("Failed to parse chat response: {}", e)))?;

        // Record privacy operation
        let duration = start_time.elapsed().as_millis() as u64;
        let _ = record_local_operation(
            DataOperation::AIProcessing,
            format!("Chat completion using local Ollama ({})", model),
            Some(message_size + ollama_response.message.content.len() as u64),
            Some(duration),
        ).await;

        Ok(ChatResponse {
            message: ollama_response.message,
            done: ollama_response.done,
            total_duration: ollama_response.total_duration,
            load_duration: ollama_response.load_duration,
            prompt_eval_count: ollama_response.prompt_eval_count,
            prompt_eval_duration: ollama_response.prompt_eval_duration,
            eval_count: ollama_response.eval_count,
            eval_duration: ollama_response.eval_duration,
        })
    }

    async fn stream_chat(
        &self,
        _model: &str,
        _messages: Vec<ChatMessage>,
        _options: Option<ChatOptions>,
    ) -> Result<Box<dyn futures::Stream<Item = Result<String, AIError>> + Send + Unpin>, AIError> {
        // Placeholder for streaming implementation
        // This would require tokio-stream and more complex response handling
        Err(AIError::ServiceUnavailable("Streaming not implemented yet".to_string()))
    }
}