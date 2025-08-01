//! Search orchestrator for combining FTS and vector search results

use super::{
    SearchQuery, SearchResult, SearchError, SearchResultType, 
    fts::FtsEngine, vector::VectorEngine
};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

/// Search orchestrator that combines multiple search engines
pub struct SearchOrchestrator {
    /// Weight for FTS results in hybrid search (0.0 - 1.0)
    fts_weight: f32,
    /// Weight for vector results in hybrid search (0.0 - 1.0)
    vector_weight: f32,
    /// Minimum score threshold for results
    min_score_threshold: f32,
}

impl SearchOrchestrator {
    /// Create new search orchestrator with default weights
    pub fn new() -> Self {
        Self {
            fts_weight: 0.6,      // Slightly favor keyword matches
            vector_weight: 0.4,   // But include semantic matches
            min_score_threshold: 0.1,
        }
    }
    
    /// Create orchestrator with custom weights
    pub fn with_weights(fts_weight: f32, vector_weight: f32) -> Self {
        let total = fts_weight + vector_weight;
        Self {
            fts_weight: fts_weight / total,
            vector_weight: vector_weight / total,
            min_score_threshold: 0.1,
        }
    }
    
    /// Perform hybrid search combining FTS and vector results
    pub async fn hybrid_search(
        &self,
        fts_engine: &FtsEngine,
        vector_engine: &VectorEngine,
        query: &SearchQuery,
    ) -> Result<Vec<SearchResult>, SearchError> {
        let start_time = Instant::now();
        
        // Execute both searches concurrently
        let (fts_results, vector_results) = tokio::try_join!(
            fts_engine.search(query),
            vector_engine.search(query)
        )?;
        
        // Merge and rank results
        let merged_results = self.merge_results(fts_results, vector_results, query)?;
        
        Ok(merged_results)
    }
    
    /// Merge results from different search engines
    fn merge_results(
        &self,
        fts_results: Vec<SearchResult>,
        vector_results: Vec<SearchResult>,
        query: &SearchQuery,
    ) -> Result<Vec<SearchResult>, SearchError> {
        let mut entry_scores: HashMap<String, CombinedScore> = HashMap::new();
        let mut all_results: HashMap<String, SearchResult> = HashMap::new();
        
        // Process FTS results
        for result in fts_results {
            let entry_id = result.id.clone();
            let weighted_score = result.score * self.fts_weight;
            
            entry_scores.insert(entry_id.clone(), CombinedScore {
                fts_score: Some(result.score),
                vector_score: None,
                combined_score: weighted_score,
                result_count: 1,
            });
            
            all_results.insert(entry_id, result);
        }
        
        // Process vector results
        for result in vector_results {
            let entry_id = result.id.clone();
            let weighted_score = result.score * self.vector_weight;
            
            match entry_scores.get_mut(&entry_id) {
                Some(existing_score) => {
                    // Entry found in both searches - combine scores
                    existing_score.vector_score = Some(result.score);
                    existing_score.combined_score += weighted_score;
                    existing_score.result_count += 1;
                    
                    // Update result to hybrid type and merge snippets
                    if let Some(existing_result) = all_results.get_mut(&entry_id) {
                        existing_result.result_type = SearchResultType::HybridMatch;
                        existing_result.score = existing_score.combined_score;
                        
                        // Merge snippets from both searches
                        let mut combined_snippets = existing_result.snippets.clone();
                        combined_snippets.extend(result.snippets);
                        
                        // Deduplicate and limit snippets
                        combined_snippets = self.deduplicate_snippets(combined_snippets);
                        existing_result.snippets = combined_snippets;
                    }
                }
                None => {
                    // Entry only found in vector search
                    entry_scores.insert(entry_id.clone(), CombinedScore {
                        fts_score: None,
                        vector_score: Some(result.score),
                        combined_score: weighted_score,
                        result_count: 1,
                    });
                    
                    all_results.insert(entry_id, result);
                }
            }
        }
        
        // Update scores in results and filter by threshold
        let mut final_results: Vec<SearchResult> = all_results
            .into_iter()
            .filter_map(|(entry_id, mut result)| {
                if let Some(score_info) = entry_scores.get(&entry_id) {
                    result.score = score_info.combined_score;
                    
                    // Apply minimum score threshold
                    if result.score >= self.min_score_threshold {
                        Some(result)
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect();
        
        // Sort by combined score descending
        final_results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        
        // Apply limit and offset
        let start_idx = query.offset as usize;
        let end_idx = std::cmp::min(start_idx + query.limit as usize, final_results.len());
        
        if start_idx >= final_results.len() {
            Ok(Vec::new())
        } else {
            Ok(final_results[start_idx..end_idx].to_vec())
        }
    }
    
    /// Deduplicate and limit snippets
    fn deduplicate_snippets(&self, mut snippets: Vec<super::SearchSnippet>) -> Vec<super::SearchSnippet> {
        let mut seen_texts = HashSet::new();
        let mut deduplicated = Vec::new();
        
        for snippet in snippets {
            let text_key = snippet.text.to_lowercase();
            if !seen_texts.contains(&text_key) && deduplicated.len() < 5 {
                seen_texts.insert(text_key);
                deduplicated.push(snippet);
            }
        }
        
        deduplicated
    }
    
    /// Boost scores based on result quality indicators
    fn boost_score(&self, mut result: SearchResult, query: &SearchQuery) -> SearchResult {
        let mut boost = 1.0;
        
        // Boost exact title matches
        if result.title.to_lowercase().contains(&query.query.to_lowercase()) {
            boost += 0.2;
        }
        
        // Boost recent entries slightly
        let days_old = chrono::Utc::now()
            .signed_duration_since(result.metadata.updated_at)
            .num_days();
        
        if days_old <= 30 {
            boost += 0.1 * (30 - days_old) as f32 / 30.0;
        }
        
        // Boost entries with more content
        if let Some(word_count) = result.metadata.word_count {
            if word_count > 500 {
                boost += 0.05;
            }
        }
        
        // Apply boost
        result.score = (result.score * boost).min(1.0);
        result
    }
    
    /// Analyze query to determine optimal search strategy
    pub fn analyze_query(&self, query: &str) -> QueryAnalysis {
        let word_count = query.split_whitespace().count();
        let has_quotes = query.contains('"');
        let has_operators = query.contains("AND") || query.contains("OR") || query.contains("NOT");
        let has_wildcards = query.contains('*') || query.contains('?');
        
        QueryAnalysis {
            word_count,
            has_quotes,
            has_operators,
            has_wildcards,
            recommended_mode: self.recommend_search_mode(word_count, has_quotes, has_operators),
            complexity: self.assess_complexity(word_count, has_quotes, has_operators),
        }
    }
    
    /// Recommend search mode based on query characteristics
    fn recommend_search_mode(&self, word_count: usize, has_quotes: bool, has_operators: bool) -> super::SearchMode {
        match (word_count, has_quotes, has_operators) {
            // Exact phrase or boolean queries - use FTS
            (_, true, _) | (_, _, true) => super::SearchMode::Keywords,
            // Single word - hybrid works well
            (1, false, false) => super::SearchMode::Hybrid,
            // Long conceptual queries - prefer semantic
            (n, false, false) if n > 6 => super::SearchMode::Semantic,
            // Medium queries - hybrid is best
            _ => super::SearchMode::Hybrid,
        }
    }
    
    /// Assess query complexity
    fn assess_complexity(&self, word_count: usize, has_quotes: bool, has_operators: bool) -> QueryComplexity {
        let mut complexity_score = word_count;
        
        if has_quotes {
            complexity_score += 2;
        }
        
        if has_operators {
            complexity_score += 3;
        }
        
        match complexity_score {
            0..=2 => QueryComplexity::Simple,
            3..=6 => QueryComplexity::Medium,
            _ => QueryComplexity::Complex,
        }
    }
}

/// Combined score information for merging results
#[derive(Debug, Clone)]
struct CombinedScore {
    fts_score: Option<f32>,
    vector_score: Option<f32>,
    combined_score: f32,
    result_count: u32,
}

/// Query analysis result
#[derive(Debug, Clone)]
pub struct QueryAnalysis {
    pub word_count: usize,
    pub has_quotes: bool,
    pub has_operators: bool,
    pub has_wildcards: bool,
    pub recommended_mode: super::SearchMode,
    pub complexity: QueryComplexity,
}

/// Query complexity levels
#[derive(Debug, Clone, PartialEq)]
pub enum QueryComplexity {
    Simple,
    Medium,
    Complex,
}

impl Default for SearchOrchestrator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{SearchResultMetadata, SearchResultType};
    
    fn create_test_result(id: &str, score: f32, result_type: SearchResultType) -> SearchResult {
        SearchResult {
            id: id.to_string(),
            title: format!("Test Entry {}", id),
            content_path: format!("/path/to/{}.md", id),
            score,
            result_type,
            snippets: Vec::new(),
            metadata: SearchResultMetadata {
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
                word_count: Some(100),
                character_count: Some(500),
                tags: Vec::new(),
                is_archived: false,
            },
        }
    }
    
    #[test]
    fn test_merge_results() {
        let orchestrator = SearchOrchestrator::new();
        
        let fts_results = vec![
            create_test_result("1", 0.9, SearchResultType::KeywordMatch),
            create_test_result("2", 0.7, SearchResultType::KeywordMatch),
        ];
        
        let vector_results = vec![
            create_test_result("1", 0.8, SearchResultType::SemanticMatch),
            create_test_result("3", 0.6, SearchResultType::SemanticMatch),
        ];
        
        let query = SearchQuery {
            query: "test".to_string(),
            mode: crate::search::SearchMode::Hybrid,
            limit: 10,
            offset: 0,
            filters: None,
            include_archived: false,
        };
        
        let merged = orchestrator.merge_results(fts_results, vector_results, &query).unwrap();
        
        // Should have 3 results total
        assert_eq!(merged.len(), 3);
        
        // Entry "1" should be hybrid with highest score
        assert_eq!(merged[0].id, "1");
        assert_eq!(merged[0].result_type, SearchResultType::HybridMatch);
        
        // Results should be sorted by score
        for i in 1..merged.len() {
            assert!(merged[i-1].score >= merged[i].score);
        }
    }
    
    #[test]
    fn test_query_analysis() {
        let orchestrator = SearchOrchestrator::new();
        
        // Simple query
        let analysis = orchestrator.analyze_query("rust");
        assert_eq!(analysis.word_count, 1);
        assert!(!analysis.has_quotes);
        assert_eq!(analysis.complexity, QueryComplexity::Simple);
        
        // Complex query
        let analysis = orchestrator.analyze_query("\"machine learning\" AND python OR tensorflow");
        assert!(analysis.has_quotes);
        assert!(analysis.has_operators);
        assert_eq!(analysis.complexity, QueryComplexity::Complex);
    }
}