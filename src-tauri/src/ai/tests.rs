//! Tests for AI service circuit breaker and resilience patterns

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::super::service::{CircuitBreaker, CircuitState};
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    /// Mock AI provider for testing
    struct MockAIProvider {
        fail_count: Arc<AtomicU32>,
        should_fail: bool,
    }

    impl MockAIProvider {
        fn new(should_fail: bool) -> Self {
            Self {
                fail_count: Arc::new(AtomicU32::new(0)),
                should_fail,
            }
        }

        fn get_call_count(&self) -> u32 {
            self.fail_count.load(Ordering::Relaxed)
        }
    }

    #[async_trait]
    impl AIProvider for MockAIProvider {
        async fn health_check(&self) -> Result<bool, AIError> {
            self.fail_count.fetch_add(1, Ordering::Relaxed);
            if self.should_fail {
                Err(AIError::ServiceUnavailable("Mock failure".to_string()))
            } else {
                Ok(true)
            }
        }

        async fn list_models(&self) -> Result<Vec<ModelInfo>, AIError> {
            if self.should_fail {
                Err(AIError::ServiceUnavailable("Mock failure".to_string()))
            } else {
                Ok(vec![ModelInfo {
                    name: "test-model".to_string(),
                    modified_at: chrono::Utc::now(),
                    size: 1000000,
                    digest: "test-digest".to_string(),
                    details: Some(ModelDetails {
                        format: "gguf".to_string(),
                        family: "llama".to_string(),
                        families: None,
                        parameter_size: "7B".to_string(),
                        quantization_level: "Q4_0".to_string(),
                    }),
                }])
            }
        }

        async fn generate_embeddings(
            &self,
            _model: &str,
            _texts: Vec<String>,
        ) -> Result<Vec<Vec<f32>>, AIError> {
            if self.should_fail {
                Err(AIError::ServiceUnavailable("Mock failure".to_string()))
            } else {
                Ok(vec![vec![0.1, 0.2, 0.3]])
            }
        }

        async fn chat_completion(
            &self,
            _model: &str,
            _messages: Vec<ChatMessage>,
            _options: Option<ChatOptions>,
        ) -> Result<ChatResponse, AIError> {
            if self.should_fail {
                Err(AIError::ServiceUnavailable("Mock failure".to_string()))
            } else {
                Ok(ChatResponse {
                    message: ChatMessage::assistant("Test response".to_string()),
                    done: true,
                    total_duration: Some(1000),
                    load_duration: Some(100),
                    prompt_eval_count: Some(10),
                    prompt_eval_duration: Some(200),
                    eval_count: Some(20),
                    eval_duration: Some(700),
                })
            }
        }

        async fn stream_chat(
            &self,
            _model: &str,
            _messages: Vec<ChatMessage>,
            _options: Option<ChatOptions>,
        ) -> Result<Box<dyn futures::Stream<Item = Result<String, AIError>> + Send + Unpin>, AIError> {
            Err(AIError::ServiceUnavailable("Streaming not implemented".to_string()))
        }
    }

    #[tokio::test]
    async fn test_circuit_breaker_opens_after_failures() {
        let mut breaker = CircuitBreaker::new(3, 1); // 3 failures, 1 second timeout
        
        // Should be closed initially
        assert_eq!(*breaker.state(), CircuitState::Closed);
        assert!(breaker.can_execute());

        // Record 2 failures - should still be closed
        breaker.record_failure();
        breaker.record_failure();
        assert_eq!(*breaker.state(), CircuitState::Closed);

        // Record 3rd failure - should open
        breaker.record_failure();
        assert_eq!(*breaker.state(), CircuitState::Open);
        assert!(!breaker.can_execute());
    }

    #[tokio::test]
    async fn test_circuit_breaker_recovers() {
        let mut breaker = CircuitBreaker::new(1, 1); // 1 failure, 1 second timeout
        
        // Force open state
        breaker.record_failure();
        assert_eq!(*breaker.state(), CircuitState::Open);
        assert!(!breaker.can_execute());

        // Wait for recovery timeout
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        
        // Should allow execution (half-open)
        assert!(breaker.can_execute());
        assert_eq!(*breaker.state(), CircuitState::HalfOpen);

        // Success should close the circuit
        breaker.record_success();
        assert_eq!(*breaker.state(), CircuitState::Closed);
    }

    #[tokio::test]
    async fn test_retry_with_exponential_backoff() {
        let mut breaker = CircuitBreaker::new(5, 30);
        let provider = MockAIProvider::new(true); // Always fail

        let start_time = std::time::Instant::now();
        let result = breaker.execute_with_retries(|| async {
            provider.health_check().await
        }).await;

        let elapsed = start_time.elapsed();
        
        // Should have failed after retries
        assert!(result.is_err());
        
        // Should have made multiple attempts (default is 3 retries + 1 initial = 4 total)
        assert_eq!(provider.get_call_count(), 4);
        
        // Should have taken some time due to backoff delays
        assert!(elapsed > std::time::Duration::from_millis(100));
    }

    #[tokio::test]
    async fn test_permanent_errors_not_retried() {
        let mut breaker = CircuitBreaker::new(5, 30);

        let result: Result<(), AIError> = breaker.execute_with_retries(|| async {
            Err(AIError::ModelNotFound("test model not found".to_string()))
        }).await;

        // Should fail immediately without retries
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), AIError::ModelNotFound(_)));
    }

    #[tokio::test]
    async fn test_error_classification() {
        // Test retryable errors
        assert!(AIError::ServiceUnavailable("test".to_string()).is_retryable());
        assert!(AIError::NetworkError("test".to_string()).is_retryable());
        assert!(AIError::Timeout("test".to_string()).is_retryable());

        // Test non-retryable errors
        assert!(!AIError::ModelNotFound("test".to_string()).is_retryable());
        assert!(!AIError::InvalidInput("test".to_string()).is_retryable());
        assert!(!AIError::ParseError("test".to_string()).is_retryable());

        // Test permanent errors
        assert!(AIError::ModelNotFound("test".to_string()).is_permanent());
        assert!(AIError::InvalidInput("test".to_string()).is_permanent());
        assert!(!AIError::ServiceUnavailable("test".to_string()).is_permanent());
    }

    #[tokio::test]
    async fn test_retry_delay_hints() {
        assert_eq!(AIError::RateLimited("test".to_string()).retry_delay_hint(), Some(30));
        assert_eq!(AIError::ServiceUnavailable("test".to_string()).retry_delay_hint(), Some(5));
        assert_eq!(AIError::NetworkError("test".to_string()).retry_delay_hint(), Some(2));
        assert_eq!(AIError::ModelNotFound("test".to_string()).retry_delay_hint(), None);
    }
}