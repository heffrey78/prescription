//! Optimized similarity computation layer with SIMD support

use super::{VectorError, VectorResult, models::*};
use rayon::prelude::*;
use std::sync::Arc;

/// Trait for similarity computation
pub trait SimilarityComputer: Send + Sync {
    /// Compute similarity between two vectors
    fn compute_similarity(
        &self,
        a: &[f32],
        b: &[f32],
        metric: SimilarityMetric,
    ) -> VectorResult<f32>;
    
    /// Compute similarity between query vector and multiple vectors
    fn compute_batch_similarity(
        &self,
        query: &[f32],
        vectors: &[&[f32]],
        metric: SimilarityMetric,
    ) -> VectorResult<Vec<f32>>;
    
    /// Find top-k most similar vectors
    fn find_top_k(
        &self,
        query: &[f32],
        vectors: &[(usize, &[f32])], // (index, vector)
        metric: SimilarityMetric,
        k: usize,
        threshold: f32,
    ) -> VectorResult<Vec<(usize, f32)>>; // (index, similarity)
}

/// Optimized similarity computer with SIMD and parallel processing
pub struct OptimizedSimilarityComputer {
    use_parallel: bool,
    parallel_threshold: usize,
}

impl OptimizedSimilarityComputer {
    /// Create new optimized similarity computer
    pub fn new() -> Self {
        Self {
            use_parallel: true,
            parallel_threshold: 100, // Use parallel processing for >100 vectors
        }
    }
    
    /// Create with custom settings
    pub fn with_settings(use_parallel: bool, parallel_threshold: usize) -> Self {
        Self {
            use_parallel,
            parallel_threshold,
        }
    }
    
    /// Optimized cosine similarity with SIMD hints
    fn cosine_similarity_optimized(&self, a: &[f32], b: &[f32]) -> VectorResult<f32> {
        if a.len() != b.len() {
            return Err(VectorError::DimensionMismatch {
                expected: a.len(),
                actual: b.len(),
            });
        }
        
        if a.is_empty() {
            return Ok(0.0);
        }
        
        // Use chunked processing for better cache locality and SIMD
        let chunk_size = 32; // Process in chunks for SIMD optimization
        let mut dot_product = 0.0f32;
        let mut norm_a_sq = 0.0f32;
        let mut norm_b_sq = 0.0f32;
        
        // Process aligned chunks
        for (chunk_a, chunk_b) in a.chunks(chunk_size).zip(b.chunks(chunk_size)) {
            let mut chunk_dot = 0.0f32;
            let mut chunk_norm_a = 0.0f32;
            let mut chunk_norm_b = 0.0f32;
            
            // Inner loop can be vectorized by compiler
            for (&ai, &bi) in chunk_a.iter().zip(chunk_b.iter()) {
                chunk_dot += ai * bi;
                chunk_norm_a += ai * ai;
                chunk_norm_b += bi * bi;
            }
            
            dot_product += chunk_dot;
            norm_a_sq += chunk_norm_a;
            norm_b_sq += chunk_norm_b;
        }
        
        let norm_a = norm_a_sq.sqrt();
        let norm_b = norm_b_sq.sqrt();
        
        if norm_a == 0.0 || norm_b == 0.0 {
            return Ok(0.0);
        }
        
        let similarity = dot_product / (norm_a * norm_b);
        
        // Clamp to valid range to handle floating point precision issues
        Ok(similarity.max(-1.0).min(1.0))
    }
    
    /// Optimized Euclidean distance
    fn euclidean_distance_optimized(&self, a: &[f32], b: &[f32]) -> VectorResult<f32> {
        if a.len() != b.len() {
            return Err(VectorError::DimensionMismatch {
                expected: a.len(),
                actual: b.len(),
            });
        }
        
        let chunk_size = 32;
        let mut sum_sq = 0.0f32;
        
        for (chunk_a, chunk_b) in a.chunks(chunk_size).zip(b.chunks(chunk_size)) {
            let mut chunk_sum = 0.0f32;
            
            for (&ai, &bi) in chunk_a.iter().zip(chunk_b.iter()) {
                let diff = ai - bi;
                chunk_sum += diff * diff;
            }
            
            sum_sq += chunk_sum;
        }
        
        Ok(sum_sq.sqrt())
    }
    
    /// Optimized dot product
    fn dot_product_optimized(&self, a: &[f32], b: &[f32]) -> VectorResult<f32> {
        if a.len() != b.len() {
            return Err(VectorError::DimensionMismatch {
                expected: a.len(),
                actual: b.len(),
            });
        }
        
        let chunk_size = 32;
        let mut dot_product = 0.0f32;
        
        for (chunk_a, chunk_b) in a.chunks(chunk_size).zip(b.chunks(chunk_size)) {
            let mut chunk_dot = 0.0f32;
            
            for (&ai, &bi) in chunk_a.iter().zip(chunk_b.iter()) {
                chunk_dot += ai * bi;
            }
            
            dot_product += chunk_dot;
        }
        
        Ok(dot_product)
    }
    
    /// Manhattan distance
    fn manhattan_distance(&self, a: &[f32], b: &[f32]) -> VectorResult<f32> {
        if a.len() != b.len() {
            return Err(VectorError::DimensionMismatch {
                expected: a.len(),
                actual: b.len(),
            });
        }
        
        let sum: f32 = a.iter()
            .zip(b.iter())
            .map(|(&ai, &bi)| (ai - bi).abs())
            .sum();
        
        Ok(sum)
    }
    
    /// Angular distance (based on cosine similarity)
    fn angular_distance(&self, a: &[f32], b: &[f32]) -> VectorResult<f32> {
        let cosine_sim = self.cosine_similarity_optimized(a, b)?;
        // Angular distance = arccos(cosine_similarity) / π
        let angle = cosine_sim.max(-1.0).min(1.0).acos();
        Ok(angle / std::f32::consts::PI)
    }
}

impl Default for OptimizedSimilarityComputer {
    fn default() -> Self {
        Self::new()
    }
}

impl SimilarityComputer for OptimizedSimilarityComputer {
    fn compute_similarity(
        &self,
        a: &[f32],
        b: &[f32],
        metric: SimilarityMetric,
    ) -> VectorResult<f32> {
        match metric {
            SimilarityMetric::Cosine => self.cosine_similarity_optimized(a, b),
            SimilarityMetric::Euclidean => {
                let distance = self.euclidean_distance_optimized(a, b)?;
                // Convert distance to similarity (higher is better)
                Ok(1.0 / (1.0 + distance))
            }
            SimilarityMetric::DotProduct => self.dot_product_optimized(a, b),
            SimilarityMetric::Manhattan => {
                let distance = self.manhattan_distance(a, b)?;
                // Convert distance to similarity (higher is better)
                Ok(1.0 / (1.0 + distance))
            }
            SimilarityMetric::Angular => {
                let distance = self.angular_distance(a, b)?;
                // Convert distance to similarity (higher is better)
                Ok(1.0 - distance)
            }
        }
    }
    
    fn compute_batch_similarity(
        &self,
        query: &[f32],
        vectors: &[&[f32]],
        metric: SimilarityMetric,
    ) -> VectorResult<Vec<f32>> {
        if vectors.is_empty() {
            return Ok(Vec::new());
        }
        
        // Use parallel processing for large batches
        if self.use_parallel && vectors.len() > self.parallel_threshold {
            vectors
                .par_iter()
                .map(|&vector| self.compute_similarity(query, vector, metric))
                .collect()
        } else {
            vectors
                .iter()
                .map(|&vector| self.compute_similarity(query, vector, metric))
                .collect()
        }
    }
    
    fn find_top_k(
        &self,
        query: &[f32],
        vectors: &[(usize, &[f32])],
        metric: SimilarityMetric,
        k: usize,
        threshold: f32,
    ) -> VectorResult<Vec<(usize, f32)>> {
        if vectors.is_empty() || k == 0 {
            return Ok(Vec::new());
        }
        
        // Compute similarities
        let similarities: VectorResult<Vec<(usize, f32)>> = if self.use_parallel && vectors.len() > self.parallel_threshold {
            vectors
                .par_iter()
                .map(|&(idx, vector)| {
                    let similarity = self.compute_similarity(query, vector, metric)?;
                    Ok((idx, similarity))
                })
                .collect()
        } else {
            vectors
                .iter()
                .map(|&(idx, vector)| {
                    let similarity = self.compute_similarity(query, vector, metric)?;
                    Ok((idx, similarity))
                })
                .collect()
        };
        
        let mut similarities = similarities?;
        
        // Filter by threshold
        similarities.retain(|(_, sim)| *sim >= threshold);
        
        // Sort by similarity (descending) and take top-k
        similarities.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        similarities.truncate(k);
        
        Ok(similarities)
    }
}

/// Similarity search engine that combines computation with indexing
pub struct SimilaritySearchEngine {
    computer: Arc<dyn SimilarityComputer>,
    enable_early_termination: bool,
    max_candidates: usize,
}

impl SimilaritySearchEngine {
    /// Create new similarity search engine
    pub fn new(computer: Arc<dyn SimilarityComputer>) -> Self {
        Self {
            computer,
            enable_early_termination: true,
            max_candidates: 10000, // Limit candidates for performance
        }
    }
    
    /// Search with early termination for performance
    pub fn search_with_early_termination(
        &self,
        query: &[f32],
        vectors: &[(usize, &[f32])],
        metric: SimilarityMetric,
        k: usize,
        threshold: f32,
    ) -> VectorResult<Vec<(usize, f32)>> {
        if !self.enable_early_termination || vectors.len() <= k * 2 {
            return self.computer.find_top_k(query, vectors, metric, k, threshold);
        }
        
        // Limit candidates for performance
        let candidates = if vectors.len() > self.max_candidates {
            &vectors[..self.max_candidates]
        } else {
            vectors
        };
        
        // Use a priority queue approach for early termination
        let mut top_results = Vec::new();
        let mut min_similarity = threshold;
        
        for &(idx, vector) in candidates {
            let similarity = self.computer.compute_similarity(query, vector, metric)?;
            
            if similarity >= min_similarity {
                top_results.push((idx, similarity));
                
                // Keep only top-k results
                if top_results.len() > k {
                    top_results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                    top_results.truncate(k);
                    min_similarity = top_results.last().unwrap().1;
                }
            }
        }
        
        // Final sort
        top_results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        Ok(top_results)
    }
    
    /// Approximate nearest neighbor search using random sampling
    pub fn approximate_search(
        &self,
        query: &[f32],
        vectors: &[(usize, &[f32])],
        metric: SimilarityMetric,
        k: usize,
        threshold: f32,
        sample_ratio: f32, // 0.0-1.0, fraction of vectors to sample
    ) -> VectorResult<Vec<(usize, f32)>> {
        use rand::seq::SliceRandom;
        use rand::thread_rng;
        
        if sample_ratio >= 1.0 || vectors.len() <= k * 2 {
            return self.computer.find_top_k(query, vectors, metric, k, threshold);
        }
        
        let sample_size = (vectors.len() as f32 * sample_ratio).ceil() as usize;
        let sample_size = sample_size.max(k * 2).min(vectors.len());
        
        // Random sampling
        let mut rng = thread_rng();
        let mut sampled_vectors: Vec<_> = vectors.to_vec();
        sampled_vectors.shuffle(&mut rng);
        sampled_vectors.truncate(sample_size);
        
        self.computer.find_top_k(query, &sampled_vectors, metric, k, threshold)
    }
    
    /// Get similarity statistics for a query against multiple vectors
    pub fn compute_similarity_stats(
        &self,
        query: &[f32],
        vectors: &[&[f32]],
        metric: SimilarityMetric,
    ) -> VectorResult<SimilarityStats> {
        let similarities = self.computer.compute_batch_similarity(query, vectors, metric)?;
        
        if similarities.is_empty() {
            return Ok(SimilarityStats::default());
        }
        
        let count = similarities.len();
        let sum: f32 = similarities.iter().sum();
        let mean = sum / count as f32;
        
        let min = similarities.iter().fold(f32::INFINITY, |a, &b| a.min(b));
        let max = similarities.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
        
        let variance = similarities.iter()
            .map(|&x| (x - mean).powi(2))
            .sum::<f32>() / count as f32;
        let std_dev = variance.sqrt();
        
        // Calculate percentiles
        let mut sorted_similarities = similarities.clone();
        sorted_similarities.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        
        let p25_idx = (count as f32 * 0.25) as usize;
        let p50_idx = (count as f32 * 0.50) as usize;
        let p75_idx = (count as f32 * 0.75) as usize;
        
        Ok(SimilarityStats {
            count,
            mean,
            std_dev,
            min,
            max,
            p25: sorted_similarities.get(p25_idx).copied().unwrap_or(0.0),
            median: sorted_similarities.get(p50_idx).copied().unwrap_or(0.0),
            p75: sorted_similarities.get(p75_idx).copied().unwrap_or(0.0),
        })
    }
}

/// Similarity statistics
#[derive(Debug, Clone)]
pub struct SimilarityStats {
    pub count: usize,
    pub mean: f32,
    pub std_dev: f32,
    pub min: f32,
    pub max: f32,
    pub p25: f32,
    pub median: f32,
    pub p75: f32,
}

impl Default for SimilarityStats {
    fn default() -> Self {
        Self {
            count: 0,
            mean: 0.0,
            std_dev: 0.0,
            min: 0.0,
            max: 0.0,
            p25: 0.0,
            median: 0.0,
            p75: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_cosine_similarity() {
        let computer = OptimizedSimilarityComputer::new();
        
        // Perfect similarity
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        let sim = computer.compute_similarity(&a, &b, SimilarityMetric::Cosine).unwrap();
        assert!((sim - 1.0).abs() < 1e-6);
        
        // Orthogonal vectors
        let a = vec![1.0, 0.0];
        let b = vec![0.0, 1.0];
        let sim = computer.compute_similarity(&a, &b, SimilarityMetric::Cosine).unwrap();
        assert!(sim.abs() < 1e-6);
        
        // Opposite vectors
        let a = vec![1.0, 0.0];
        let b = vec![-1.0, 0.0];
        let sim = computer.compute_similarity(&a, &b, SimilarityMetric::Cosine).unwrap();
        assert!((sim + 1.0).abs() < 1e-6);
    }
    
    #[test]
    fn test_batch_similarity() {
        let computer = OptimizedSimilarityComputer::new();
        let query = vec![1.0, 0.0, 0.0];
        let v1 = vec![1.0, 0.0, 0.0];
        let v2 = vec![0.0, 1.0, 0.0];
        let v3 = vec![-1.0, 0.0, 0.0];
        let vectors = vec![
            v1.as_slice(),
            v2.as_slice(),
            v3.as_slice(),
        ];
        
        let similarities = computer.compute_batch_similarity(
            &query,
            &vectors,
            SimilarityMetric::Cosine,
        ).unwrap();
        
        assert_eq!(similarities.len(), 3);
        assert!((similarities[0] - 1.0).abs() < 1e-6); // Perfect match
        assert!(similarities[1].abs() < 1e-6); // Orthogonal
        assert!((similarities[2] + 1.0).abs() < 1e-6); // Opposite
    }
    
    #[test]
    fn test_top_k_search() {
        let computer = OptimizedSimilarityComputer::new();
        let query = vec![1.0, 0.0, 0.0];
        let v0 = vec![1.0, 0.0, 0.0];
        let v1 = vec![0.8, 0.6, 0.0];
        let v2 = vec![0.0, 1.0, 0.0];
        let v3 = vec![0.6, 0.8, 0.0];
        let vectors = vec![
            (0, v0.as_slice()), // similarity = 1.0
            (1, v1.as_slice()), // similarity = 0.8
            (2, v2.as_slice()), // similarity = 0.0
            (3, v3.as_slice()), // similarity = 0.6
        ];
        
        let results = computer.find_top_k(
            &query,
            &vectors,
            SimilarityMetric::Cosine,
            2,
            0.5, // threshold
        ).unwrap();
        
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].0, 0); // Best match first
        assert_eq!(results[1].0, 1); // Second best
        assert!(results[0].1 > results[1].1); // Descending order
    }
}