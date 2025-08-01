//! Isolated circuit breaker tests

#[cfg(test)]
mod tests {
    use super::super::service::{CircuitBreaker, CircuitState};
    use super::super::AIError;

    #[test]
    fn test_circuit_breaker_opens_after_failures() {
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

    #[test]
    fn test_error_classification() {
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

    #[test]
    fn test_retry_delay_hints() {
        assert_eq!(AIError::RateLimited("test".to_string()).retry_delay_hint(), Some(30));
        assert_eq!(AIError::ServiceUnavailable("test".to_string()).retry_delay_hint(), Some(5));
        assert_eq!(AIError::NetworkError("test".to_string()).retry_delay_hint(), Some(2));
        assert_eq!(AIError::ModelNotFound("test".to_string()).retry_delay_hint(), None);
    }

    #[test]
    fn test_backoff_delay_calculation() {
        let breaker = CircuitBreaker::new(5, 30);
        
        // Test that delays increase exponentially
        let delay1 = breaker.calculate_backoff_delay(0);
        let delay2 = breaker.calculate_backoff_delay(1);
        let delay3 = breaker.calculate_backoff_delay(2);
        
        // Should increase (with jitter, but base should be exponential)
        assert!(delay2 >= delay1);
        assert!(delay3 >= delay2);
        
        // Should cap at max delay
        let max_delay = breaker.calculate_backoff_delay(10);
        assert!(max_delay.as_millis() <= 5000 + 500); // max + some jitter allowance
    }
}