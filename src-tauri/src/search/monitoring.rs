use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc, Duration};
use serde::{Serialize, Deserialize};
use crate::search::{SearchMode, SearchMetrics};

/// Performance monitoring configuration
#[derive(Debug, Clone)]
pub struct MonitoringConfig {
    /// How long to retain performance metrics (in hours)
    pub retention_hours: i64,
    /// Maximum number of slow queries to track
    pub max_slow_queries: usize,
    /// Threshold for considering a query slow (in milliseconds)
    pub slow_query_threshold_ms: u64,
    /// How often to compute aggregated statistics (in minutes)
    pub aggregation_interval_minutes: i64,
    /// Enable detailed per-query tracking
    pub enable_detailed_tracking: bool,
}

impl Default for MonitoringConfig {
    fn default() -> Self {
        Self {
            retention_hours: 24,
            max_slow_queries: 100,
            slow_query_threshold_ms: 1000,
            aggregation_interval_minutes: 5,
            enable_detailed_tracking: true,
        }
    }
}

/// Search performance metrics for monitoring
#[derive(Debug, Clone, Serialize)]
pub struct SearchPerformanceMetrics {
    /// Current search statistics
    pub current_stats: SearchStats,
    /// Historical performance data
    pub historical_stats: Vec<HistoricalSearchStats>,
    /// Slow query tracking
    pub slow_queries: Vec<SlowQueryRecord>,
    /// Cache performance
    pub cache_performance: CachePerformanceMetrics,
    /// System resource usage
    pub resource_usage: ResourceUsageMetrics,
    /// Performance trends
    pub trends: PerformanceTrends,
}

/// Current search statistics
#[derive(Debug, Clone, Serialize)]
pub struct SearchStats {
    /// Total number of searches performed
    pub total_searches: u64,
    /// Average search time in milliseconds
    pub avg_search_time_ms: f32,
    /// 95th percentile search time
    pub p95_search_time_ms: f32,
    /// 99th percentile search time
    pub p99_search_time_ms: f32,
    /// Searches per second (last minute)
    pub searches_per_second: f32,
    /// Error rate (percentage)
    pub error_rate_percent: f32,
    /// Distribution by search mode
    pub mode_distribution: HashMap<SearchMode, u64>,
    /// Time since monitoring started
    pub uptime_seconds: i64,
}

/// Historical search statistics (aggregated by time window)
#[derive(Debug, Clone, Serialize)]
pub struct HistoricalSearchStats {
    pub timestamp: DateTime<Utc>,
    pub total_searches: u64,
    pub avg_search_time_ms: f32,
    pub error_count: u64,
    pub mode_distribution: HashMap<SearchMode, u64>,
}

/// Slow query record for optimization analysis
#[derive(Debug, Clone, Serialize)]
pub struct SlowQueryRecord {
    pub query: String,
    pub mode: SearchMode,
    pub execution_time_ms: u64,
    pub timestamp: DateTime<Utc>,
    pub result_count: i32,
    pub error: Option<String>,
}

/// Cache performance metrics
#[derive(Debug, Clone, Serialize)]
pub struct CachePerformanceMetrics {
    pub hit_rate_percent: f32,
    pub miss_rate_percent: f32,
    pub total_requests: u64,
    pub cache_size_mb: f32,
    pub eviction_rate: f32,
    pub average_lookup_time_ms: f32,
}

/// System resource usage metrics
#[derive(Debug, Clone, Serialize)]
pub struct ResourceUsageMetrics {
    pub memory_usage_mb: f32,
    pub memory_usage_percent: f32,
    pub cpu_usage_percent: f32,
    pub disk_io_mb_per_sec: f32,
    pub active_connections: u32,
}

/// Performance trends analysis
#[derive(Debug, Clone, Serialize)]
pub struct PerformanceTrends {
    pub search_time_trend: TrendDirection,
    pub error_rate_trend: TrendDirection,
    pub cache_hit_rate_trend: TrendDirection,
    pub throughput_trend: TrendDirection,
    pub memory_usage_trend: TrendDirection,
}

#[derive(Debug, Clone, Serialize)]
pub enum TrendDirection {
    Improving,
    Stable,
    Degrading,
    Unknown,
}

/// Individual search execution record
#[derive(Debug, Clone)]
struct SearchExecutionRecord {
    query: String,
    mode: SearchMode,
    execution_time_ms: u64,
    timestamp: DateTime<Utc>,
    result_count: i32,
    cache_hit: bool,
    error: Option<String>,
}

/// Performance monitoring service
pub struct SearchPerformanceMonitor {
    config: MonitoringConfig,
    execution_records: Arc<RwLock<Vec<SearchExecutionRecord>>>,
    slow_queries: Arc<RwLock<Vec<SlowQueryRecord>>>,
    historical_stats: Arc<RwLock<Vec<HistoricalSearchStats>>>,
    start_time: DateTime<Utc>,
}

impl SearchPerformanceMonitor {
    pub fn new(config: MonitoringConfig) -> Self {
        Self {
            config,
            execution_records: Arc::new(RwLock::new(Vec::new())),
            slow_queries: Arc::new(RwLock::new(Vec::new())),
            historical_stats: Arc::new(RwLock::new(Vec::new())),
            start_time: Utc::now(),
        }
    }
    
    /// Record a search execution
    pub async fn record_search(
        &self,
        query: &str,
        mode: SearchMode,
        metrics: &SearchMetrics,
        cache_hit: bool,
        error: Option<String>,
    ) {
        let record = SearchExecutionRecord {
            query: query.to_string(),
            mode: mode.clone(),
            execution_time_ms: metrics.total_time_ms,
            timestamp: Utc::now(),
            result_count: metrics.total_results,
            cache_hit,
            error: error.clone(),
        };
        
        // Add to execution records
        if self.config.enable_detailed_tracking {
            let mut records = self.execution_records.write().await;
            records.push(record.clone());
            
            // Clean up old records
            let cutoff = Utc::now() - Duration::hours(self.config.retention_hours);
            records.retain(|r| r.timestamp > cutoff);
        }
        
        // Track slow queries
        if metrics.total_time_ms >= self.config.slow_query_threshold_ms {
            let slow_query = SlowQueryRecord {
                query: query.to_string(),
                mode,
                execution_time_ms: metrics.total_time_ms,
                timestamp: Utc::now(),
                result_count: metrics.total_results,
                error,
            };
            
            let mut slow_queries = self.slow_queries.write().await;
            slow_queries.push(slow_query);
            
            // Keep only the most recent slow queries
            if slow_queries.len() > self.config.max_slow_queries {
                slow_queries.remove(0);
            }
        }
    }
    
    /// Get comprehensive performance metrics
    pub async fn get_metrics(
        &self,
        cache_stats: &crate::search::cache::SearchCacheStats,
    ) -> SearchPerformanceMetrics {
        let current_stats = self.calculate_current_stats().await;
        let historical_stats = self.historical_stats.read().await.clone();
        let slow_queries = self.slow_queries.read().await.clone();
        let cache_performance = self.calculate_cache_performance(cache_stats);
        let resource_usage = self.get_resource_usage().await;
        let trends = self.calculate_trends(&historical_stats, &current_stats).await;
        
        SearchPerformanceMetrics {
            current_stats,
            historical_stats,
            slow_queries,
            cache_performance,
            resource_usage,
            trends,
        }
    }
    
    /// Calculate current search statistics
    async fn calculate_current_stats(&self) -> SearchStats {
        let records = self.execution_records.read().await;
        
        if records.is_empty() {
            return SearchStats {
                total_searches: 0,
                avg_search_time_ms: 0.0,
                p95_search_time_ms: 0.0,
                p99_search_time_ms: 0.0,
                searches_per_second: 0.0,
                error_rate_percent: 0.0,
                mode_distribution: HashMap::new(),
                uptime_seconds: (Utc::now() - self.start_time).num_seconds(),
            };
        }
        
        let total_searches = records.len() as u64;
        let total_time: u64 = records.iter().map(|r| r.execution_time_ms).sum();
        let avg_search_time_ms = total_time as f32 / total_searches as f32;
        
        // Calculate percentiles
        let mut times: Vec<u64> = records.iter().map(|r| r.execution_time_ms).collect();
        times.sort_unstable();
        
        let p95_index = (times.len() as f32 * 0.95) as usize;
        let p99_index = (times.len() as f32 * 0.99) as usize;
        let p95_search_time_ms = times.get(p95_index.saturating_sub(1)).copied().unwrap_or(0) as f32;
        let p99_search_time_ms = times.get(p99_index.saturating_sub(1)).copied().unwrap_or(0) as f32;
        
        // Calculate searches per second (last minute)
        let one_minute_ago = Utc::now() - Duration::seconds(60);
        let recent_searches = records.iter()
            .filter(|r| r.timestamp > one_minute_ago)
            .count();
        let searches_per_second = recent_searches as f32 / 60.0;
        
        // Calculate error rate
        let error_count = records.iter().filter(|r| r.error.is_some()).count();
        let error_rate_percent = (error_count as f32 / total_searches as f32) * 100.0;
        
        // Mode distribution
        let mut mode_distribution = HashMap::new();
        for record in records.iter() {
            *mode_distribution.entry(record.mode.clone()).or_insert(0) += 1;
        }
        
        SearchStats {
            total_searches,
            avg_search_time_ms,
            p95_search_time_ms,
            p99_search_time_ms,
            searches_per_second,
            error_rate_percent,
            mode_distribution,
            uptime_seconds: (Utc::now() - self.start_time).num_seconds(),
        }
    }
    
    /// Calculate cache performance metrics
    fn calculate_cache_performance(&self, cache_stats: &crate::search::cache::SearchCacheStats) -> CachePerformanceMetrics {
        let total_requests = cache_stats.hit_count + cache_stats.miss_count;
        let hit_rate_percent = cache_stats.hit_ratio * 100.0;
        let miss_rate_percent = 100.0 - hit_rate_percent;
        
        CachePerformanceMetrics {
            hit_rate_percent,
            miss_rate_percent,
            total_requests,
            cache_size_mb: cache_stats.total_memory_mb,
            eviction_rate: cache_stats.eviction_count as f32 / total_requests.max(1) as f32,
            average_lookup_time_ms: 1.0, // Placeholder - would need actual measurement
        }
    }
    
    /// Get system resource usage (placeholder implementation)
    async fn get_resource_usage(&self) -> ResourceUsageMetrics {
        // In a real implementation, this would use system APIs to get actual metrics
        ResourceUsageMetrics {
            memory_usage_mb: 150.0, // Placeholder
            memory_usage_percent: 25.0,
            cpu_usage_percent: 15.0,
            disk_io_mb_per_sec: 5.0,
            active_connections: 1,
        }
    }
    
    /// Calculate performance trends
    async fn calculate_trends(
        &self,
        historical_stats: &[HistoricalSearchStats],
        current_stats: &SearchStats,
    ) -> PerformanceTrends {
        if historical_stats.len() < 2 {
            return PerformanceTrends {
                search_time_trend: TrendDirection::Unknown,
                error_rate_trend: TrendDirection::Unknown,
                cache_hit_rate_trend: TrendDirection::Unknown,
                throughput_trend: TrendDirection::Unknown,
                memory_usage_trend: TrendDirection::Unknown,
            };
        }
        
        // Compare current metrics with recent historical data
        let recent = &historical_stats[historical_stats.len() - 1];
        let older = &historical_stats[historical_stats.len().saturating_sub(3)];
        
        PerformanceTrends {
            search_time_trend: self.compare_trend(older.avg_search_time_ms, recent.avg_search_time_ms, false),
            error_rate_trend: TrendDirection::Unknown, // Would need error rate in historical stats
            cache_hit_rate_trend: TrendDirection::Unknown, // Would need cache metrics in historical stats
            throughput_trend: self.compare_trend(older.total_searches as f32, recent.total_searches as f32, true),
            memory_usage_trend: TrendDirection::Unknown, // Would need memory metrics
        }
    }
    
    /// Compare two values to determine trend direction
    fn compare_trend(&self, old_value: f32, new_value: f32, higher_is_better: bool) -> TrendDirection {
        let change_percent = ((new_value - old_value) / old_value.max(0.1)) * 100.0;
        
        match change_percent {
            change if change.abs() < 5.0 => TrendDirection::Stable,
            change if change > 0.0 => {
                if higher_is_better {
                    TrendDirection::Improving
                } else {
                    TrendDirection::Degrading
                }
            }
            _ => {
                if higher_is_better {
                    TrendDirection::Degrading
                } else {
                    TrendDirection::Improving
                }
            }
        }
    }
    
    /// Aggregate statistics for historical tracking
    pub async fn aggregate_stats(&self) {
        let current_stats = self.calculate_current_stats().await;
        
        let historical_stat = HistoricalSearchStats {
            timestamp: Utc::now(),
            total_searches: current_stats.total_searches,
            avg_search_time_ms: current_stats.avg_search_time_ms,
            error_count: (current_stats.total_searches as f32 * current_stats.error_rate_percent / 100.0) as u64,
            mode_distribution: current_stats.mode_distribution,
        };
        
        let mut historical_stats = self.historical_stats.write().await;
        historical_stats.push(historical_stat);
        
        // Clean up old historical data
        let cutoff = Utc::now() - Duration::hours(self.config.retention_hours);
        historical_stats.retain(|stat| stat.timestamp > cutoff);
    }
    
    /// Get top slow queries for optimization
    pub async fn get_top_slow_queries(&self, limit: usize) -> Vec<SlowQueryRecord> {
        let slow_queries = self.slow_queries.read().await;
        let mut queries = slow_queries.clone();
        
        // Sort by execution time (slowest first)
        queries.sort_by(|a, b| b.execution_time_ms.cmp(&a.execution_time_ms));
        queries.truncate(limit);
        
        queries
    }
    
    /// Check if performance is healthy
    pub async fn is_healthy(&self) -> bool {
        let current_stats = self.calculate_current_stats();
        let stats = current_stats.await;
        
        // Define health thresholds
        const MAX_AVG_SEARCH_TIME_MS: f32 = 500.0;
        const MAX_ERROR_RATE_PERCENT: f32 = 5.0;
        const MAX_P99_SEARCH_TIME_MS: f32 = 2000.0;
        
        stats.avg_search_time_ms < MAX_AVG_SEARCH_TIME_MS
            && stats.error_rate_percent < MAX_ERROR_RATE_PERCENT
            && stats.p99_search_time_ms < MAX_P99_SEARCH_TIME_MS
    }
    
    /// Generate performance report
    pub async fn generate_report(&self, cache_stats: &crate::search::cache::SearchCacheStats) -> String {
        let metrics = self.get_metrics(cache_stats).await;
        
        format!(
            r#"
# Search Performance Report

## Current Statistics
- Total Searches: {}
- Average Search Time: {:.2}ms
- 95th Percentile: {:.2}ms
- 99th Percentile: {:.2}ms
- Searches/Second: {:.2}
- Error Rate: {:.2}%
- Uptime: {}s

## Cache Performance  
- Hit Rate: {:.1}%
- Cache Size: {:.2}MB
- Total Requests: {}

## Resource Usage
- Memory: {:.1}MB ({:.1}%)
- CPU: {:.1}%
- Disk I/O: {:.1}MB/s

## Top Slow Queries
{}

## Performance Health: {}
"#,
            metrics.current_stats.total_searches,
            metrics.current_stats.avg_search_time_ms,
            metrics.current_stats.p95_search_time_ms,
            metrics.current_stats.p99_search_time_ms,
            metrics.current_stats.searches_per_second,
            metrics.current_stats.error_rate_percent,
            metrics.current_stats.uptime_seconds,
            
            metrics.cache_performance.hit_rate_percent,
            metrics.cache_performance.cache_size_mb,
            metrics.cache_performance.total_requests,
            
            metrics.resource_usage.memory_usage_mb,
            metrics.resource_usage.memory_usage_percent,
            metrics.resource_usage.cpu_usage_percent,
            metrics.resource_usage.disk_io_mb_per_sec,
            
            metrics.slow_queries.iter()
                .take(5)
                .map(|q| format!("- {} ({}ms)", q.query, q.execution_time_ms))
                .collect::<Vec<_>>()
                .join("\n"),
            
            if self.is_healthy().await { "HEALTHY" } else { "DEGRADED" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::SearchMode;
    
    #[tokio::test]
    async fn test_performance_monitoring() {
        let config = MonitoringConfig::default();
        let monitor = SearchPerformanceMonitor::new(config);
        
        // Record some test searches
        let metrics = crate::search::SearchMetrics {
            total_time_ms: 150,
            fts_time_ms: 75,
            vector_time_ms: 50,
            merge_time_ms: 25,
            total_results: 10,
            fts_results: 5,
            vector_results: 5,
            mode_used: SearchMode::Hybrid,
        };
        
        monitor.record_search("test query", SearchMode::Hybrid, &metrics, false, None).await;
        monitor.record_search("another query", SearchMode::Keywords, &metrics, true, None).await;
        
        let cache_stats = crate::search::cache::SearchCacheStats {
            total_entries: 10,
            total_memory_bytes: 1024 * 1024,
            total_memory_mb: 1.0,
            hit_count: 8,
            miss_count: 2,
            hit_ratio: 0.8,
            eviction_count: 0,
            expired_count: 0,
            oldest_entry_age_seconds: 100,
            newest_entry_age_seconds: 10,
            average_access_count: 2.5,
        };
        
        let performance_metrics = monitor.get_metrics(&cache_stats).await;
        
        assert_eq!(performance_metrics.current_stats.total_searches, 2);
        assert_eq!(performance_metrics.current_stats.avg_search_time_ms, 150.0);
        assert_eq!(performance_metrics.cache_performance.hit_rate_percent, 80.0);
        assert!(monitor.is_healthy().await);
    }
}