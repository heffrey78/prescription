//! Advanced ranking algorithms for search results

use super::{SearchResult, SearchQuery, SearchResultType};
use std::collections::HashMap;

/// Advanced ranking system for search results
pub struct RankingEngine {
    /// Feature weights for ranking
    weights: RankingWeights,
}

/// Configurable weights for different ranking features
#[derive(Debug, Clone)]
pub struct RankingWeights {
    /// Base relevance score weight (0.0 - 1.0)
    pub relevance: f32,
    /// Recency boost weight (0.0 - 1.0)
    pub recency: f32,
    /// Content quality weight (0.0 - 1.0)
    pub quality: f32,
    /// User engagement weight (0.0 - 1.0) - for future use
    pub engagement: f32,
    /// Tag relevance weight (0.0 - 1.0)  
    pub tag_relevance: f32,
    /// Title match boost (0.0 - 1.0)
    pub title_match: f32,
}

impl Default for RankingWeights {
    fn default() -> Self {
        Self {
            relevance: 0.5,
            recency: 0.15,
            quality: 0.15,
            engagement: 0.0, // Not implemented yet
            tag_relevance: 0.1,
            title_match: 0.1,
        }
    }
}

impl RankingEngine {
    /// Create new ranking engine with default weights
    pub fn new() -> Self {
        Self {
            weights: RankingWeights::default(),
        }
    }
    
    /// Create ranking engine with custom weights
    pub fn with_weights(weights: RankingWeights) -> Self {
        Self { weights }
    }
    
    /// Re-rank search results using advanced scoring
    pub fn rerank_results(&self, mut results: Vec<SearchResult>, query: &SearchQuery) -> Vec<SearchResult> {
        // Calculate advanced scores for all results
        for result in &mut results {
            result.score = self.calculate_advanced_score(result, query);
        }
        
        // Sort by new scores
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        
        // Apply diversity to avoid too many similar results
        self.apply_diversity_filter(results, query)
    }
    
    /// Calculate advanced relevance score
    fn calculate_advanced_score(&self, result: &SearchResult, query: &SearchQuery) -> f32 {
        let mut total_score = 0.0;
        
        // Base relevance score (from search engine)
        total_score += result.score * self.weights.relevance;
        
        // Recency boost
        total_score += self.calculate_recency_score(result) * self.weights.recency;
        
        // Content quality score
        total_score += self.calculate_quality_score(result) * self.weights.quality;
        
        // Tag relevance score
        total_score += self.calculate_tag_relevance(result, query) * self.weights.tag_relevance;
        
        // Title match boost
        total_score += self.calculate_title_match_score(result, query) * self.weights.title_match;
        
        // Ensure score stays within 0.0 - 1.0 range
        total_score.min(1.0)
    }
    
    /// Calculate recency-based score boost
    fn calculate_recency_score(&self, result: &SearchResult) -> f32 {
        let now = chrono::Utc::now();
        let days_since_update = now
            .signed_duration_since(result.metadata.updated_at)
            .num_days();
        
        // Exponential decay over time
        let decay_rate = 0.1; // Adjust for faster/slower decay
        let recency_score = (-decay_rate * days_since_update as f32).exp();
        
        recency_score.min(1.0)
    }
    
    /// Calculate content quality score
    fn calculate_quality_score(&self, result: &SearchResult) -> f32 {
        let mut quality_score = 0.5; // Base quality
        
        // Word count indicates substantial content
        if let Some(word_count) = result.metadata.word_count {
            match word_count {
                0..=50 => quality_score += 0.0,    // Very short
                51..=200 => quality_score += 0.1,  // Short
                201..=500 => quality_score += 0.2, // Medium
                501..=1000 => quality_score += 0.3, // Long
                _ => quality_score += 0.4,         // Very long
            }
        }
        
        // Number of snippets indicates content richness
        let snippet_count = result.snippets.len();
        quality_score += (snippet_count as f32 * 0.05).min(0.2);
        
        // Tag count indicates good organization
        let tag_count = result.metadata.tags.len();
        quality_score += (tag_count as f32 * 0.02).min(0.1);
        
        quality_score.min(1.0)
    }
    
    /// Calculate tag relevance score
    fn calculate_tag_relevance(&self, result: &SearchResult, query: &SearchQuery) -> f32 {
        let query_lower = query.query.to_lowercase();
        let query_words: Vec<&str> = query_lower.split_whitespace().collect();
        
        let mut relevance_score = 0.0;
        let total_tags = result.metadata.tags.len() as f32;
        
        if total_tags == 0.0 {
            return 0.0;
        }
        
        for tag in &result.metadata.tags {
            let tag_lower = tag.to_lowercase();
            
            // Exact tag match
            if query_words.iter().any(|&word| word == tag_lower) {
                relevance_score += 1.0;
            }
            // Partial tag match
            else if query_words.iter().any(|&word| tag_lower.contains(word) || word.contains(&tag_lower)) {
                relevance_score += 0.5;
            }
        }
        
        // Normalize by tag count
        (relevance_score / total_tags).min(1.0)
    }
    
    /// Calculate title match score
    fn calculate_title_match_score(&self, result: &SearchResult, query: &SearchQuery) -> f32 {
        let title_lower = result.title.to_lowercase();
        let query_lower = query.query.to_lowercase();
        let query_words: Vec<&str> = query_lower.split_whitespace().collect();
        
        let mut match_score = 0.0;
        
        // Check for exact title match
        if title_lower == query_lower {
            return 1.0;
        }
        
        // Check for phrase match in title
        if title_lower.contains(&query_lower) {
            match_score += 0.8;
        }
        
        // Check for individual word matches
        let total_words = query_words.len() as f32;
        let matching_words = query_words.iter()
            .filter(|&&word| title_lower.contains(word))
            .count() as f32;
        
        match_score += (matching_words / total_words) * 0.6;
        
        match_score.min(1.0)
    }
    
    /// Apply diversity filter to avoid too many similar results
    fn apply_diversity_filter(&self, mut results: Vec<SearchResult>, _query: &SearchQuery) -> Vec<SearchResult> {
        if results.len() <= 5 {
            return results; // No need to diversify small result sets
        }
        
        let mut diversified = Vec::new();
        let mut used_tags: HashMap<String, u32> = HashMap::new();
        let max_per_tag = 3; // Maximum results per tag
        
        for result in results {
            let mut should_include = true;
            
            // Check tag diversity
            for tag in &result.metadata.tags {
                let count = used_tags.get(tag).unwrap_or(&0);
                if *count >= max_per_tag {
                    should_include = false;
                    break;
                }
            }
            
            if should_include || diversified.len() < 10 {
                // Update tag counts
                for tag in &result.metadata.tags {
                    *used_tags.entry(tag.clone()).or_insert(0) += 1;
                }
                diversified.push(result);
            }
            
            // Stop if we have enough results
            if diversified.len() >= 20 {
                break;
            }
        }
        
        diversified
    }
    
    /// Get ranking explanation for debugging
    pub fn explain_ranking(&self, result: &SearchResult, query: &SearchQuery) -> RankingExplanation {
        RankingExplanation {
            total_score: result.score,
            relevance_score: result.score * self.weights.relevance,
            recency_score: self.calculate_recency_score(result) * self.weights.recency,
            quality_score: self.calculate_quality_score(result) * self.weights.quality,
            tag_relevance_score: self.calculate_tag_relevance(result, query) * self.weights.tag_relevance,
            title_match_score: self.calculate_title_match_score(result, query) * self.weights.title_match,
            factors: self.get_ranking_factors(result, query),
        }
    }
    
    /// Get detailed ranking factors for a result
    fn get_ranking_factors(&self, result: &SearchResult, query: &SearchQuery) -> Vec<RankingFactor> {
        let mut factors = Vec::new();
        
        // Age factor
        let days_old = chrono::Utc::now()
            .signed_duration_since(result.metadata.updated_at)
            .num_days();
        factors.push(RankingFactor {
            name: "Age".to_string(),
            value: days_old as f32,
            impact: if days_old <= 7 { "Positive" } else if days_old <= 30 { "Neutral" } else { "Negative" }.to_string(),
        });
        
        // Content length factor
        if let Some(word_count) = result.metadata.word_count {
            factors.push(RankingFactor {
                name: "Word Count".to_string(),
                value: word_count as f32,
                impact: if word_count > 200 { "Positive" } else { "Neutral" }.to_string(),
            });
        }
        
        // Tag count factor
        factors.push(RankingFactor {
            name: "Tag Count".to_string(),
            value: result.metadata.tags.len() as f32,
            impact: if result.metadata.tags.len() > 2 { "Positive" } else { "Neutral" }.to_string(),
        });
        
        // Result type factor
        factors.push(RankingFactor {
            name: "Match Type".to_string(),
            value: match result.result_type {
                SearchResultType::HybridMatch => 3.0,
                SearchResultType::KeywordMatch => 2.0,
                SearchResultType::SemanticMatch => 1.0,
            },
            impact: "Varies".to_string(),
        });
        
        factors
    }
}

/// Ranking explanation for debugging and transparency
#[derive(Debug, Clone)]
pub struct RankingExplanation {
    pub total_score: f32,
    pub relevance_score: f32,
    pub recency_score: f32,
    pub quality_score: f32,
    pub tag_relevance_score: f32,
    pub title_match_score: f32,
    pub factors: Vec<RankingFactor>,
}

/// Individual ranking factor
#[derive(Debug, Clone)]
pub struct RankingFactor {
    pub name: String,
    pub value: f32,
    pub impact: String,
}

impl Default for RankingEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{SearchResultMetadata, SearchResultType};
    
    fn create_test_result(
        id: &str, 
        title: &str, 
        word_count: Option<i32>,
        tags: Vec<String>,
        days_old: i64
    ) -> SearchResult {
        let created_at = chrono::Utc::now() - chrono::Duration::days(days_old);
        
        SearchResult {
            id: id.to_string(),
            title: title.to_string(),
            content_path: format!("/path/to/{}.md", id),
            score: 0.5, // Base score
            result_type: SearchResultType::KeywordMatch,
            snippets: Vec::new(),
            metadata: SearchResultMetadata {
                created_at,
                updated_at: created_at,
                word_count,
                character_count: word_count.map(|w| w * 5),
                tags,
                is_archived: false,
            },
        }
    }
    
    #[test]
    fn test_recency_scoring() {
        let engine = RankingEngine::new();
        
        let recent = create_test_result("1", "Recent Post", Some(100), vec![], 1);
        let old = create_test_result("2", "Old Post", Some(100), vec![], 365);
        
        let recent_score = engine.calculate_recency_score(&recent);
        let old_score = engine.calculate_recency_score(&old);
        
        assert!(recent_score > old_score);
    }
    
    #[test]
    fn test_quality_scoring() {
        let engine = RankingEngine::new();
        
        let short = create_test_result("1", "Short", Some(50), vec![], 1);
        let long = create_test_result("2", "Long", Some(1000), vec!["tag1".to_string(), "tag2".to_string()], 1);
        
        let short_score = engine.calculate_quality_score(&short);
        let long_score = engine.calculate_quality_score(&long);
        
        assert!(long_score > short_score);
    }
    
    #[test]
    fn test_title_match_scoring() {
        let engine = RankingEngine::new();
        
        let exact_match = create_test_result("1", "rust programming", Some(100), vec![], 1);
        let partial_match = create_test_result("2", "learning rust basics", Some(100), vec![], 1);
        let no_match = create_test_result("3", "python tutorial", Some(100), vec![], 1);
        
        let query = SearchQuery {
            query: "rust programming".to_string(),
            mode: super::super::SearchMode::Hybrid,
            limit: 10,
            offset: 0,
            filters: None,
            include_archived: false,
        };
        
        let exact_score = engine.calculate_title_match_score(&exact_match, &query);
        let partial_score = engine.calculate_title_match_score(&partial_match, &query);
        let no_score = engine.calculate_title_match_score(&no_match, &query);
        
        assert!(exact_score > partial_score);
        assert!(partial_score > no_score);
    }
}