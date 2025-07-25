//! AI service with circuit breaker pattern and model management

use super::{models::*, AIError, AIProvider, OllamaClient};
use chrono::{DateTime, Utc};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Circuit breaker states
#[derive(Debug, Clone, PartialEq)]
pub enum CircuitState {
    Closed,   // Normal operation
    Open,     // Service unavailable
    HalfOpen, // Testing if service is back
}

/// Circuit breaker for AI service
#[derive(Debug)]
pub struct CircuitBreaker {
    state: CircuitState,
    failure_count: u32,
    last_failure_time: Option<DateTime<Utc>>,
    failure_threshold: u32,
    recovery_timeout: chrono::Duration,
}

impl CircuitBreaker {
    pub fn new(failure_threshold: u32, recovery_timeout_seconds: i64) -> Self {
        Self {
            state: CircuitState::Closed,
            failure_count: 0,
            last_failure_time: None,
            failure_threshold,
            recovery_timeout: chrono::Duration::seconds(recovery_timeout_seconds),
        }
    }

    pub fn can_execute(&mut self) -> bool {
        match self.state {
            CircuitState::Closed => true,
            CircuitState::Open => {
                if let Some(last_failure) = self.last_failure_time {
                    if Utc::now() - last_failure > self.recovery_timeout {
                        self.state = CircuitState::HalfOpen;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            CircuitState::HalfOpen => true,
        }
    }

    pub fn record_success(&mut self) {
        self.failure_count = 0;
        self.state = CircuitState::Closed;
        self.last_failure_time = None;
    }

    pub fn record_failure(&mut self) {
        self.failure_count += 1;
        self.last_failure_time = Some(Utc::now());

        if self.failure_count >= self.failure_threshold {
            self.state = CircuitState::Open;
        }
    }

    pub fn state(&self) -> &CircuitState {
        &self.state
    }
}

/// AI service with resilience patterns
pub struct AIService {
    provider: Arc<dyn AIProvider + Send + Sync>,
    circuit_breaker: Arc<RwLock<CircuitBreaker>>,
    default_model: Arc<RwLock<Option<String>>>,
    embedding_model: Arc<RwLock<Option<String>>>,
    last_status: Arc<RwLock<AIServiceStatus>>,
}

impl AIService {
    /// Create new AI service with Ollama client
    pub fn new(base_url: Option<String>) -> Result<Self, AIError> {
        let client = OllamaClient::new(base_url)?;
        
        Ok(Self {
            provider: Arc::new(client),
            circuit_breaker: Arc::new(RwLock::new(CircuitBreaker::new(3, 30))), // 3 failures, 30s timeout
            default_model: Arc::new(RwLock::new(None)),
            embedding_model: Arc::new(RwLock::new(None)),
            last_status: Arc::new(RwLock::new(AIServiceStatus {
                available: false,
                models_count: 0,
                default_model: None,
                embedding_model: None,
                last_check: Utc::now(),
                error_message: None,
            })),
        })
    }

    /// Execute operation with circuit breaker protection
    async fn execute_with_circuit_breaker<T, F, Fut>(&self, operation: F) -> Result<T, AIError>
    where
        F: FnOnce(Arc<dyn AIProvider + Send + Sync>) -> Fut,
        Fut: std::future::Future<Output = Result<T, AIError>>,
    {
        let mut breaker = self.circuit_breaker.write().await;
        
        if !breaker.can_execute() {
            return Err(AIError::ServiceUnavailable(
                "AI service circuit breaker is open".to_string()
            ));
        }
        drop(breaker);

        let result = operation(self.provider.clone()).await;
        
        let mut breaker = self.circuit_breaker.write().await;
        match &result {
            Ok(_) => breaker.record_success(),
            Err(_) => breaker.record_failure(),
        }

        result
    }

    /// Check service health and update status
    pub async fn check_health(&self) -> Result<AIServiceStatus, AIError> {
        let result = self.execute_with_circuit_breaker(|provider| async move {
            let available = provider.health_check().await?;
            let models = if available {
                provider.list_models().await.unwrap_or_default()
            } else {
                Vec::new()
            };

            Ok((available, models))
        }).await;

        let status = match result {
            Ok((available, models)) => {
                let default_model = self.default_model.read().await.clone()
                    .or_else(|| models.first().map(|m| m.name.clone()));
                
                let embedding_model = self.embedding_model.read().await.clone()
                    .or_else(|| {
                        models.iter()
                            .find(|m| m.name.contains("embed") || m.name.contains("nomic"))
                            .map(|m| m.name.clone())
                    });

                AIServiceStatus {
                    available,
                    models_count: models.len(),
                    default_model,
                    embedding_model,
                    last_check: Utc::now(),
                    error_message: None,
                }
            }
            Err(e) => {
                AIServiceStatus {
                    available: false,
                    models_count: 0,
                    default_model: None,
                    embedding_model: None,
                    last_check: Utc::now(),
                    error_message: Some(e.to_string()),
                }
            }
        };

        *self.last_status.write().await = status.clone();
        Ok(status)
    }

    /// Get current service status
    pub async fn get_status(&self) -> AIServiceStatus {
        self.last_status.read().await.clone()
    }

    /// List available models
    pub async fn list_models(&self) -> Result<Vec<ModelInfo>, AIError> {
        self.execute_with_circuit_breaker(|provider| async move {
            provider.list_models().await
        }).await
    }

    /// Generate embeddings with fallback
    pub async fn generate_embeddings(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>, AIError> {
        let model = {
            let embedding_model = self.embedding_model.read().await;
            embedding_model.clone().unwrap_or_else(|| "nomic-embed-text".to_string())
        };

        self.execute_with_circuit_breaker(|provider| {
            let model = model.clone();
            let texts = texts.clone();
            async move {
                provider.generate_embeddings(&model, texts).await
            }
        }).await
    }

    /// Chat completion with default model
    pub async fn chat_completion(
        &self,
        messages: Vec<ChatMessage>,
        options: Option<ChatOptions>,
    ) -> Result<ChatResponse, AIError> {
        let model = {
            let default_model = self.default_model.read().await;
            default_model.clone().unwrap_or_else(|| "llama3.2".to_string())
        };

        self.execute_with_circuit_breaker(|provider| {
            let model = model.clone();
            let messages = messages.clone();
            let options = options.clone();
            async move {
                provider.chat_completion(&model, messages, options).await
            }
        }).await
    }

    /// Set default model for chat
    pub async fn set_default_model(&self, model: String) {
        *self.default_model.write().await = Some(model);
    }

    /// Set embedding model
    pub async fn set_embedding_model(&self, model: String) {
        *self.embedding_model.write().await = Some(model);
    }

    /// Get circuit breaker state
    pub async fn get_circuit_state(&self) -> CircuitState {
        self.circuit_breaker.read().await.state().clone()
    }

    /// Analyze text content (combines multiple AI operations)
    pub async fn analyze_content(&self, content: &str) -> Result<ContentAnalysis, AIError> {
        let messages = vec![
            ChatMessage::system("You are a helpful assistant that analyzes text content. Provide a brief summary, key themes, and suggested tags."),
            ChatMessage::user(format!("Please analyze this text and provide:\n1. A brief summary (2-3 sentences)\n2. Key themes (3-5 themes)\n3. Suggested tags (5-8 tags)\n\nText:\n{}", content))
        ];

        let response = self.chat_completion(messages, None).await?;
        
        // Generate embeddings for semantic search
        let embeddings = self.generate_embeddings(vec![content.to_string()]).await
            .unwrap_or_default();

        Ok(ContentAnalysis {
            summary: extract_summary(&response.message.content),
            themes: extract_themes(&response.message.content),
            suggested_tags: extract_tags(&response.message.content),
            embeddings: embeddings.first().cloned(),
            word_count: content.split_whitespace().count(),
            character_count: content.chars().count(),
        })
    }
}

/// Content analysis result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ContentAnalysis {
    pub summary: String,
    pub themes: Vec<String>,
    pub suggested_tags: Vec<String>,
    pub embeddings: Option<Vec<f32>>,
    pub word_count: usize,
    pub character_count: usize,
}

/// Extract summary from AI response (simple parsing)
fn extract_summary(response: &str) -> String {
    // Simple extraction - in practice, this would be more sophisticated
    if let Some(summary_start) = response.find("summary") {
        if let Some(line_end) = response[summary_start..].find('\n') {
            response[summary_start..summary_start + line_end]
                .trim_start_matches("summary:")
                .trim_start_matches("Summary:")
                .trim()
                .to_string()
        } else {
            "No summary available".to_string()
        }
    } else {
        response.lines().take(2).collect::<Vec<_>>().join(" ")
    }
}

/// Extract themes from AI response
fn extract_themes(response: &str) -> Vec<String> {
    // Simple extraction - look for numbered or bulleted lists
    response
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('-') || line.chars().next().map_or(false, |c| c.is_numeric()) {
                Some(line.trim_start_matches(|c: char| c.is_numeric() || c == '.' || c == '-' || c.is_whitespace()).to_string())
            } else {
                None
            }
        })
        .take(5)
        .collect()
}

/// Extract tags from AI response
fn extract_tags(response: &str) -> Vec<String> {
    // Simple extraction - look for comma-separated tags
    if let Some(tags_section) = response.to_lowercase().find("tags") {
        let remaining = &response[tags_section..];
        if let Some(line) = remaining.lines().nth(1) {
            return line
                .split(',')
                .map(|tag| tag.trim().to_string())
                .filter(|tag| !tag.is_empty())
                .take(8)
                .collect();
        }
    }
    
    Vec::new()
}