//! AI service with circuit breaker pattern and model management

use super::{models::*, AIError, AIProvider, OllamaClient};
use chrono::{DateTime, Utc};
use std::sync::Arc;
use tokio::sync::RwLock;
use rand::Rng;

/// Circuit breaker states
#[derive(Debug, Clone, PartialEq)]
pub enum CircuitState {
    Closed,   // Normal operation
    Open,     // Service unavailable
    HalfOpen, // Testing if service is back
}

/// Retry configuration with exponential backoff
#[derive(Debug, Clone)]
pub struct RetryConfig {
    pub max_retries: u32,
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
    pub jitter_factor: f64,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            base_delay_ms: 100,
            max_delay_ms: 5000,
            jitter_factor: 0.1,
        }
    }
}

/// Circuit breaker for AI service
#[derive(Debug)]
pub struct CircuitBreaker {
    state: CircuitState,
    failure_count: u32,
    last_failure_time: Option<DateTime<Utc>>,
    failure_threshold: u32,
    recovery_timeout: chrono::Duration,
    retry_config: RetryConfig,
}

impl CircuitBreaker {
    pub fn new(failure_threshold: u32, recovery_timeout_seconds: i64) -> Self {
        Self {
            state: CircuitState::Closed,
            failure_count: 0,
            last_failure_time: None,
            failure_threshold,
            recovery_timeout: chrono::Duration::seconds(recovery_timeout_seconds),
            retry_config: RetryConfig::default(),
        }
    }

    pub fn with_retry_config(mut self, config: RetryConfig) -> Self {
        self.retry_config = config;
        self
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

    /// Calculate delay for exponential backoff with jitter
    pub fn calculate_backoff_delay(&self, attempt: u32) -> std::time::Duration {
        let base_delay = self.retry_config.base_delay_ms as f64;
        let exponential_delay = base_delay * (2.0_f64.powi(attempt as i32));
        let capped_delay = exponential_delay.min(self.retry_config.max_delay_ms as f64);
        
        // Add jitter to prevent thundering herd
        let mut rng = rand::thread_rng();
        let jitter = rng.gen_range(-self.retry_config.jitter_factor..=self.retry_config.jitter_factor);
        let jittered_delay = capped_delay * (1.0 + jitter);
        
        std::time::Duration::from_millis(jittered_delay.max(0.0) as u64)
    }

    /// Execute operation with retries and exponential backoff
    pub async fn execute_with_retries<T, F, Fut>(&mut self, operation: F) -> Result<T, AIError>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = Result<T, AIError>>,
    {
        let mut last_error = None;
        
        for attempt in 0..=self.retry_config.max_retries {
            if !self.can_execute() {
                return Err(AIError::ServiceUnavailable(
                    "Circuit breaker is open".to_string()
                ));
            }

            match operation().await {
                Ok(result) => {
                    self.record_success();
                    return Ok(result);
                }
                Err(error) => {
                    // Don't retry permanent errors
                    if error.is_permanent() {
                        self.record_failure();
                        return Err(error);
                    }

                    // Skip retry if error is not retryable
                    if !error.is_retryable() {
                        self.record_failure();
                        return Err(error);
                    }

                    self.record_failure();
                    last_error = Some(error.clone());
                    
                    // Don't retry on the last attempt
                    if attempt < self.retry_config.max_retries {
                        let delay = if let Some(hint) = error.retry_delay_hint() {
                            std::time::Duration::from_secs(hint)
                        } else {
                            self.calculate_backoff_delay(attempt)
                        };
                        tokio::time::sleep(delay).await;
                    }
                }
            }
        }
        
        Err(last_error.unwrap_or_else(|| 
            AIError::ServiceUnavailable("Max retries exceeded".to_string())
        ))
    }
}

/// AI service with resilience patterns
#[derive(Clone)]
pub struct AIService {
    provider: Arc<dyn AIProvider + Send + Sync>,
    circuit_breaker: Arc<RwLock<CircuitBreaker>>,
    default_model: Arc<RwLock<Option<String>>>,
    embedding_model: Arc<RwLock<Option<String>>>,
    last_status: Arc<RwLock<AIServiceStatus>>,
    health_check_interval: std::time::Duration,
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
            health_check_interval: std::time::Duration::from_secs(60), // Check every minute
        })
    }

    /// Start periodic health monitoring
    pub async fn start_health_monitoring(&self) {
        let service = self.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(service.health_check_interval);
            loop {
                interval.tick().await;
                if let Err(e) = service.check_health().await {
                    log::debug!("Periodic health check failed: {}", e);
                }
            }
        });
    }

    /// Execute operation with circuit breaker protection and retries
    async fn execute_with_circuit_breaker<T, F, Fut>(&self, operation: F) -> Result<T, AIError>
    where
        F: Fn(Arc<dyn AIProvider + Send + Sync>) -> Fut + Copy,
        Fut: std::future::Future<Output = Result<T, AIError>>,
    {
        let mut breaker = self.circuit_breaker.write().await;
        
        let result = breaker.execute_with_retries(|| {
            let provider = self.provider.clone();
            operation(provider)
        }).await;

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

    /// Analyze text content with graceful degradation
    pub async fn analyze_content(&self, content: &str) -> ContentAnalysis {
        // Always provide basic metrics regardless of AI availability
        let word_count = content.split_whitespace().count();
        let character_count = content.chars().count();
        
        // Try AI analysis with fallback to basic analysis
        match self.try_ai_analysis(content).await {
            Ok(analysis) => analysis,
            Err(_) => {
                // Fallback to basic analysis when AI is unavailable
                self.fallback_content_analysis(content, word_count, character_count)
            }
        }
    }

    /// Attempt AI-powered content analysis
    async fn try_ai_analysis(&self, content: &str) -> Result<ContentAnalysis, AIError> {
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

    /// Fallback content analysis when AI is unavailable
    fn fallback_content_analysis(&self, content: &str, word_count: usize, character_count: usize) -> ContentAnalysis {
        // Basic text analysis without AI
        let lines: Vec<&str> = content.lines().collect();
        let summary = if lines.len() > 2 {
            format!("{} {}", lines[0], lines[1])
        } else {
            content.chars().take(200).collect::<String>()
        };

        // Extract basic themes from common words
        let themes = self.extract_basic_themes(content);
        
        // Generate basic tags from content
        let suggested_tags = self.generate_basic_tags(content);

        ContentAnalysis {
            summary,
            themes,
            suggested_tags,
            embeddings: None, // No embeddings available without AI
            word_count,
            character_count,
        }
    }

    /// Extract basic themes using simple word frequency
    fn extract_basic_themes(&self, content: &str) -> Vec<String> {
        let lowercase_content = content.to_lowercase();
        let words: Vec<&str> = lowercase_content
            .split_whitespace()
            .filter(|word| word.len() > 4) // Filter short words
            .collect();

        let mut word_counts = std::collections::HashMap::new();
        for word in words {
            *word_counts.entry(word).or_insert(0) += 1;
        }

        let mut sorted_words: Vec<_> = word_counts.into_iter().collect();
        sorted_words.sort_by(|a, b| b.1.cmp(&a.1));

        sorted_words
            .into_iter()
            .take(5)
            .map(|(word, _)| word.to_string())
            .collect()
    }

    /// Generate basic tags from content structure
    fn generate_basic_tags(&self, content: &str) -> Vec<String> {
        let mut tags = Vec::new();
        
        // Add length-based tags
        let word_count = content.split_whitespace().count();
        if word_count < 50 {
            tags.push("short".to_string());
        } else if word_count > 500 {
            tags.push("long".to_string());
        }

        // Add format-based tags
        if content.contains("```") {
            tags.push("code".to_string());
        }
        if content.contains("- ") || content.contains("* ") {
            tags.push("list".to_string());
        }
        if content.contains("# ") {
            tags.push("structured".to_string());
        }

        tags.extend(vec!["personal".to_string(), "journal".to_string()]);
        tags.truncate(8);
        tags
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