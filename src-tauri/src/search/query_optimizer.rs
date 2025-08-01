//! Smart query optimization and adaptive caching
//! 
//! Provides intelligent query analysis, optimization recommendations,
//! and adaptive caching strategies based on usage patterns.

use crate::search::{SearchQuery, SearchMode, SearchResult, SearchMetrics};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc, Duration};
use serde::{Serialize, Deserialize};

/// Query pattern analysis and optimization
#[derive(Debug, Clone, Serialize)]
pub struct QueryAnalysis {
    pub query: String,
    pub word_count: usize,
    pub has_quotes: bool,
    pub has_operators: bool,
    pub has_wildcards: bool,
    pub estimated_complexity: QueryComplexity,
    pub recommended_mode: SearchMode,
    pub cache_priority: CachePriority,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum QueryComplexity {
    Simple,     // Single word, basic query
    Medium,     // Multiple words, some operators
    Complex,    // Advanced operators, wildcards, complex filters
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum CachePriority {
    High,       // Frequently used, should be cached longer
    Medium,     // Moderate usage
    Low,        // Rarely used, cache briefly
    Skip,       // Don't cache (too unique/large)
}

/// Query usage statistics for optimization
#[derive(Debug, Clone)]
pub struct QueryStats {
    pub query: String,
    pub usage_count: u64,
    pub last_used: DateTime<Utc>,
    pub average_execution_time: f32,
    pub cache_hit_ratio: f32,
    pub preferred_mode: SearchMode,
    pub result_size_stats: ResultSizeStats,
}

#[derive(Debug, Clone)]
pub struct ResultSizeStats {
    pub average_results: f32,
    pub max_results: i32,
    pub min_results: i32,
    pub typical_range: (i32, i32),
}

/// Adaptive cache configuration
#[derive(Debug, Clone)]
pub struct AdaptiveCacheConfig {
    pub base_ttl_seconds: i64,
    pub max_ttl_seconds: i64,
    pub min_ttl_seconds: i64,
    pub usage_multiplier: f32,
    pub complexity_factor: f32,
    pub result_size_factor: f32,
}

impl Default for AdaptiveCacheConfig {
    fn default() -> Self {
        Self {
            base_ttl_seconds: 1800,     // 30 minutes base
            max_ttl_seconds: 7200,      // 2 hours max
            min_ttl_seconds: 300,       // 5 minutes min
            usage_multiplier: 1.5,
            complexity_factor: 0.8,
            result_size_factor: 0.9,
        }
    }
}

/// Smart query optimizer
pub struct QueryOptimizer {
    query_stats: Arc<RwLock<HashMap<String, QueryStats>>>,
    config: AdaptiveCacheConfig,
}

impl QueryOptimizer {
    pub fn new(config: AdaptiveCacheConfig) -> Self {
        Self {
            query_stats: Arc::new(RwLock::new(HashMap::new())),
            config,
        }
    }

    /// Analyze query and provide optimization recommendations
    pub async fn analyze_query(&self, query: &SearchQuery) -> QueryAnalysis {
        let query_text = &query.query;
        let words: Vec<&str> = query_text.split_whitespace().collect();
        let word_count = words.len();
        
        // Detect query features
        let has_quotes = query_text.contains('"');
        let has_operators = query_text.contains("AND") || 
                           query_text.contains("OR") || 
                           query_text.contains("NOT") ||
                           query_text.contains('+') ||
                           query_text.contains('-');
        let has_wildcards = query_text.contains('*') || query_text.contains('?');

        // Determine complexity
        let complexity = if word_count == 1 && !has_operators && !has_wildcards {
            QueryComplexity::Simple
        } else if word_count <= 3 && !has_wildcards && !has_quotes {
            QueryComplexity::Medium
        } else {
            QueryComplexity::Complex
        };

        // Recommend search mode based on query characteristics
        let recommended_mode = self.recommend_search_mode(&complexity, has_quotes, has_operators, query).await;

        // Determine cache priority
        let cache_priority = self.determine_cache_priority(query_text, &complexity).await;

        QueryAnalysis {
            query: query_text.clone(),
            word_count,
            has_quotes,
            has_operators,
            has_wildcards,
            estimated_complexity: complexity,
            recommended_mode,
            cache_priority,
        }
    }

    /// Recommend optimal search mode based on query characteristics
    async fn recommend_search_mode(
        &self, 
        complexity: &QueryComplexity, 
        has_quotes: bool, 
        has_operators: bool,
        query: &SearchQuery
    ) -> SearchMode {
        // Check historical performance if available
        let stats = self.query_stats.read().await;
        if let Some(query_stat) = stats.get(&query.query) {
            // Use historically successful mode
            return query_stat.preferred_mode.clone();
        }

        // Use heuristics for new queries
        match complexity {
            QueryComplexity::Simple => {
                // Simple queries work well with both modes, prefer hybrid
                SearchMode::Hybrid
            },
            QueryComplexity::Medium => {
                if has_quotes || has_operators {
                    // Structured queries benefit from keyword search
                    SearchMode::Keywords
                } else {
                    // Natural queries benefit from semantic search
                    SearchMode::Semantic
                }
            },
            QueryComplexity::Complex => {
                // Complex queries often need keyword precision
                SearchMode::Keywords
            },
        }
    }

    /// Determine cache priority based on query characteristics
    async fn determine_cache_priority(&self, query: &str, complexity: &QueryComplexity) -> CachePriority {
        let stats = self.query_stats.read().await;
        
        if let Some(query_stat) = stats.get(query) {
            // Base priority on usage frequency
            if query_stat.usage_count >= 10 {
                CachePriority::High
            } else if query_stat.usage_count >= 3 {
                CachePriority::Medium
            } else {
                CachePriority::Low
            }
        } else {
            // New query - base on complexity
            match complexity {
                QueryComplexity::Simple => CachePriority::Medium,
                QueryComplexity::Medium => CachePriority::Low,
                QueryComplexity::Complex => CachePriority::Skip, // Don't cache complex unique queries
            }
        }
    }

    /// Calculate adaptive TTL based on query characteristics and usage
    pub async fn calculate_adaptive_ttl(&self, query: &str, analysis: &QueryAnalysis) -> i64 {
        let mut ttl = self.config.base_ttl_seconds;
        
        // Adjust based on cache priority
        ttl = match analysis.cache_priority {
            CachePriority::High => ttl * 2,
            CachePriority::Medium => ttl,
            CachePriority::Low => ttl / 2,
            CachePriority::Skip => return 0, // Don't cache
        };

        // Adjust based on usage frequency
        let stats = self.query_stats.read().await;
        if let Some(query_stat) = stats.get(query) {
            let usage_factor = (query_stat.usage_count as f32).log10() * self.config.usage_multiplier;
            ttl = (ttl as f32 * (1.0 + usage_factor)) as i64;
        }

        // Adjust based on complexity
        let complexity_factor = match analysis.estimated_complexity {
            QueryComplexity::Simple => 1.0,
            QueryComplexity::Medium => self.config.complexity_factor,
            QueryComplexity::Complex => self.config.complexity_factor * 0.8,
        };
        ttl = (ttl as f32 * complexity_factor) as i64;

        // Clamp to bounds
        ttl.clamp(self.config.min_ttl_seconds, self.config.max_ttl_seconds)
    }

    /// Record query execution for learning
    pub async fn record_execution(
        &self,
        query: &str,
        mode: SearchMode,
        execution_time: f32,
        result_count: i32,
        cache_hit: bool,
    ) {
        let mut stats = self.query_stats.write().await;
        
        match stats.get_mut(query) {
            Some(stat) => {
                // Update existing stats
                stat.usage_count += 1;
                stat.last_used = Utc::now();
                
                // Update moving average for execution time
                stat.average_execution_time = 
                    (stat.average_execution_time + execution_time) / 2.0;
                
                // Update cache hit ratio
                let total_requests = stat.usage_count as f32;
                let hit_count = if cache_hit { 1.0 } else { 0.0 };
                stat.cache_hit_ratio = 
                    (stat.cache_hit_ratio * (total_requests - 1.0) + hit_count) / total_requests;
                
                // Update result size stats
                stat.result_size_stats.average_results = 
                    (stat.result_size_stats.average_results + result_count as f32) / 2.0;
                stat.result_size_stats.max_results = 
                    stat.result_size_stats.max_results.max(result_count);
                stat.result_size_stats.min_results = 
                    stat.result_size_stats.min_results.min(result_count);
                
                // Update preferred mode based on performance
                if execution_time < stat.average_execution_time {
                    stat.preferred_mode = mode;
                }
            },
            None => {
                // Create new stats entry
                let new_stat = QueryStats {
                    query: query.to_string(),
                    usage_count: 1,
                    last_used: Utc::now(),
                    average_execution_time: execution_time,
                    cache_hit_ratio: if cache_hit { 1.0 } else { 0.0 },
                    preferred_mode: mode,
                    result_size_stats: ResultSizeStats {
                        average_results: result_count as f32,
                        max_results: result_count,
                        min_results: result_count,
                        typical_range: (result_count, result_count),
                    },
                };
                
                stats.insert(query.to_string(), new_stat);
            }
        }
    }

    /// Get optimization recommendations for slow queries
    pub async fn get_slow_query_recommendations(&self, min_execution_time: f32) -> Vec<OptimizationRecommendation> {
        let stats = self.query_stats.read().await;
        let mut recommendations = Vec::new();

        for (query, stat) in stats.iter() {
            if stat.average_execution_time > min_execution_time {
                let mut recommendation = OptimizationRecommendation {
                    query: query.clone(),
                    current_avg_time: stat.average_execution_time,
                    usage_count: stat.usage_count,
                    recommendations: Vec::new(),
                };

                // Analyze and suggest optimizations
                if stat.cache_hit_ratio < 0.3 {
                    recommendation.recommendations.push(
                        "Consider increasing cache TTL for this frequently used query".to_string()
                    );
                }

                if stat.result_size_stats.average_results > 100.0 {
                    recommendation.recommendations.push(
                        "Query returns many results - consider adding filters or limiting result size".to_string()
                    );
                }

                if stat.preferred_mode != SearchMode::Keywords && stat.average_execution_time > min_execution_time * 2.0 {
                    recommendation.recommendations.push(
                        "Consider using keyword search mode for better performance".to_string()
                    );
                }

                recommendations.push(recommendation);
            }
        }

        // Sort by execution time (slowest first)
        recommendations.sort_by(|a, b| b.current_avg_time.partial_cmp(&a.current_avg_time).unwrap());
        recommendations
    }

    /// Clean up old query statistics
    pub async fn cleanup_old_stats(&self, max_age_days: i64) {
        let mut stats = self.query_stats.write().await;
        let cutoff = Utc::now() - Duration::days(max_age_days);
        
        stats.retain(|_, stat| stat.last_used > cutoff);
    }

    /// Get performance summary
    pub async fn get_performance_summary(&self) -> PerformanceSummary {
        let stats = self.query_stats.read().await;
        
        if stats.is_empty() {
            return PerformanceSummary::default();
        }

        let total_queries = stats.len();
        let total_executions: u64 = stats.values().map(|s| s.usage_count).sum();
        let avg_execution_time: f32 = stats.values().map(|s| s.average_execution_time).sum::<f32>() / total_queries as f32;
        let avg_cache_hit_ratio: f32 = stats.values().map(|s| s.cache_hit_ratio).sum::<f32>() / total_queries as f32;
        
        let slow_queries = stats.values().filter(|s| s.average_execution_time > 1000.0).count();
        let frequently_used = stats.values().filter(|s| s.usage_count >= 10).count();

        PerformanceSummary {
            total_unique_queries: total_queries,
            total_executions,
            average_execution_time_ms: avg_execution_time,
            average_cache_hit_ratio: avg_cache_hit_ratio,
            slow_queries_count: slow_queries,
            frequently_used_queries: frequently_used,
        }
    }
}

/// Optimization recommendation for slow queries
#[derive(Debug, Clone, Serialize)]
pub struct OptimizationRecommendation {
    pub query: String,
    pub current_avg_time: f32,
    pub usage_count: u64,
    pub recommendations: Vec<String>,
}

/// Performance summary statistics
#[derive(Debug, Clone, Serialize, Default)]
pub struct PerformanceSummary {
    pub total_unique_queries: usize,
    pub total_executions: u64,
    pub average_execution_time_ms: f32,
    pub average_cache_hit_ratio: f32,
    pub slow_queries_count: usize,
    pub frequently_used_queries: usize,
}