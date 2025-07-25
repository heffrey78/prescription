//! Vector similarity search engine implementation

use super::{SearchQuery, SearchResult, SearchError, SearchResultType, SearchSnippet, SnippetType, SearchResultMetadata, extract_snippets};
use crate::database::DatabasePool;
use crate::ai::AIService;
use sqlx::Row;
use std::sync::Arc;
use std::time::Instant;

/// Vector search engine for semantic similarity
pub struct VectorEngine {
    pool: DatabasePool,
    ai_service: Option<Arc<AIService>>,
}

impl VectorEngine {
    /// Create new vector engine instance
    pub async fn new(pool: DatabasePool) -> Result<Self, SearchError> {
        // Try to get AI service - it's optional for vector search
        let ai_service = match AIService::new(None) {
            Ok(service) => Some(Arc::new(service)),
            Err(_) => None,
        };
        
        Ok(Self { 
            pool,
            ai_service,
        })
    }
    
    /// Perform vector similarity search
    pub async fn search(&self, query: &SearchQuery) -> Result<Vec<SearchResult>, SearchError> {
        // Check if AI service is available
        let ai_service = self.ai_service.as_ref()
            .ok_or_else(|| SearchError::VectorError("AI service not available".to_string()))?;
        
        let start_time = Instant::now();
        
        // Generate query embedding
        let query_embedding = ai_service
            .generate_embeddings(vec![query.query.clone()])
            .await
            .map_err(|e| SearchError::VectorError(format!("Failed to generate query embedding: {}", e)))?;
        
        let query_vector = query_embedding
            .first()
            .ok_or_else(|| SearchError::VectorError("No embedding generated for query".to_string()))?;
        
        // Search for similar embeddings
        let similar_entries = self.find_similar_entries(query_vector, &query).await?;
        
        let mut results = Vec::new();
        
        for (entry_id, similarity_score) in similar_entries {
            // Get entry details
            if let Ok(entry_data) = self.get_entry_details(&entry_id).await {
                let snippets = self.create_semantic_snippets(&entry_data.content, &query.query).await;
                
                // Get tags for this entry
                let tags = self.get_entry_tags(&entry_id).await?;
                
                let result = SearchResult {
                    id: entry_id,
                    title: entry_data.title,
                    content_path: entry_data.content_path,
                    score: similarity_score,
                    result_type: SearchResultType::SemanticMatch,
                    snippets,
                    metadata: SearchResultMetadata {
                        created_at: entry_data.created_at,
                        updated_at: entry_data.updated_at,
                        word_count: entry_data.word_count,
                        character_count: entry_data.character_count,
                        tags,
                        is_archived: entry_data.is_archived,
                    },
                };
                
                results.push(result);
            }
        }
        
        // Sort by similarity score descending
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        
        Ok(results)
    }
    
    /// Find entries with similar embeddings
    async fn find_similar_entries(
        &self, 
        query_vector: &[f32], 
        query: &SearchQuery
    ) -> Result<Vec<(String, f32)>, SearchError> {
        // Build SQL query for similarity search
        let mut sql = String::from(r#"
            SELECT 
                e.id,
                emb.embedding
            FROM entries e
            JOIN embeddings emb ON e.id = emb.entry_id
            WHERE e.is_deleted = FALSE
                AND emb.embedding_type = 'full'
        "#);
        
        // Add archive filter
        if !query.include_archived {
            sql.push_str(" AND e.is_archived = FALSE");
        }
        
        // Add tag filters if specified
        if let Some(ref filters) = query.filters {
            if let Some(ref tags) = filters.tags {
                if !tags.is_empty() {
                    sql.push_str(" AND e.id IN (
                        SELECT et.entry_id 
                        FROM entry_tags et 
                        JOIN tags t ON et.tag_id = t.id 
                        WHERE t.name IN (");
                    
                    let tag_placeholders: Vec<String> = tags.iter()
                        .map(|_| "?".to_string())
                        .collect();
                    sql.push_str(&tag_placeholders.join(", "));
                    sql.push_str("))");
                }
            }
            
            // Add date range filters
            if let Some(ref date_range) = filters.date_range {
                if let Some(start) = date_range.start {
                    sql.push_str(&format!(" AND e.created_at >= '{}'", start.format("%Y-%m-%d %H:%M:%S")));
                }
                if let Some(end) = date_range.end {
                    sql.push_str(&format!(" AND e.created_at <= '{}'", end.format("%Y-%m-%d %H:%M:%S")));
                }
            }
        }
        
        sql.push_str(" ORDER BY e.updated_at DESC");
        
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await?;
        
        let mut similarities = Vec::new();
        
        for row in rows {
            let entry_id: String = row.try_get("id")?;
            let embedding_blob: Vec<u8> = row.try_get("embedding")?;
            
            // Convert blob back to f32 vector
            let embedding_vector = self.blob_to_vector(&embedding_blob)?;
            
            // Calculate cosine similarity
            let similarity = self.cosine_similarity(query_vector, &embedding_vector);
            
            // Only include results above similarity threshold
            if similarity > 0.1 {
                similarities.push((entry_id, similarity));
            }
        }
        
        // Sort by similarity score descending and limit results
        similarities.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        similarities.truncate(query.limit as usize);
        
        Ok(similarities)
    }
    
    /// Get detailed entry information
    async fn get_entry_details(&self, entry_id: &str) -> Result<EntryData, SearchError> {
        let sql = r#"
            SELECT 
                id,
                title,
                content_path,
                created_at,
                updated_at,
                word_count,
                character_count,
                is_archived
            FROM entries 
            WHERE id = ? AND is_deleted = FALSE
        "#;
        
        let row = sqlx::query(sql)
            .bind(entry_id)
            .fetch_one(&self.pool)
            .await?;
        
        // Try to read content from file (simplified for now)
        let content = self.read_entry_content(&row.try_get::<String, _>("content_path")?).await
            .unwrap_or_default();
        
        Ok(EntryData {
            id: row.try_get("id")?,
            title: row.try_get("title")?,
            content_path: row.try_get("content_path")?,
            content,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
            word_count: row.try_get("word_count").ok(),
            character_count: row.try_get("character_count").ok(),
            is_archived: row.try_get("is_archived").unwrap_or(false),
        })
    }
    
    /// Create semantic snippets using AI analysis
    async fn create_semantic_snippets(&self, content: &str, query: &str) -> Vec<SearchSnippet> {
        // For now, create simple snippets based on content relevance
        // In the future, this could use AI to identify most relevant sections
        let snippets = extract_snippets(content, &[query.to_string()], 200, 3);
        
        snippets.into_iter()
            .enumerate()
            .map(|(i, text)| SearchSnippet {
                text,
                snippet_type: SnippetType::Content,
                offset: i * 200, // Approximation
            })
            .collect()
    }
    
    /// Get tags associated with an entry
    async fn get_entry_tags(&self, entry_id: &str) -> Result<Vec<String>, SearchError> {
        let sql = r#"
            SELECT t.name
            FROM tags t
            JOIN entry_tags et ON t.id = et.tag_id
            WHERE et.entry_id = ?
            ORDER BY t.name
        "#;
        
        let rows = sqlx::query(sql)
            .bind(entry_id)
            .fetch_all(&self.pool)
            .await?;
        
        let tags = rows.into_iter()
            .filter_map(|row| row.try_get::<String, _>("name").ok())
            .collect();
        
        Ok(tags)
    }
    
    /// Read entry content from file system (placeholder implementation)
    async fn read_entry_content(&self, _content_path: &str) -> Result<String, SearchError> {
        // TODO: Implement actual file reading
        // For now, return empty content
        Ok(String::new())
    }
    
    /// Convert binary blob back to f32 vector
    fn blob_to_vector(&self, blob: &[u8]) -> Result<Vec<f32>, SearchError> {
        if blob.len() % 4 != 0 {
            return Err(SearchError::VectorError("Invalid embedding blob size".to_string()));
        }
        
        let mut vector = Vec::with_capacity(blob.len() / 4);
        
        for chunk in blob.chunks_exact(4) {
            let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
            let float_val = f32::from_le_bytes(bytes);
            vector.push(float_val);
        }
        
        Ok(vector)
    }
    
    /// Calculate cosine similarity between two vectors
    fn cosine_similarity(&self, a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() {
            return 0.0;
        }
        
        let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
        
        if norm_a == 0.0 || norm_b == 0.0 {
            return 0.0;
        }
        
        dot_product / (norm_a * norm_b)
    }
}

/// Entry data structure for internal use
#[derive(Debug)]
struct EntryData {
    id: String,
    title: String,
    content_path: String,
    content: String,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
    word_count: Option<i32>,
    character_count: Option<i32>,
    is_archived: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_cosine_similarity() {
        let engine = VectorEngine { 
            pool: todo!(),
            ai_service: None,
        };
        
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        assert!((engine.cosine_similarity(&a, &b) - 1.0).abs() < 1e-6);
        
        let a = vec![1.0, 0.0];
        let b = vec![0.0, 1.0];
        assert!((engine.cosine_similarity(&a, &b) - 0.0).abs() < 1e-6);
        
        let a = vec![1.0, 1.0];
        let b = vec![1.0, 1.0];
        assert!((engine.cosine_similarity(&a, &b) - 1.0).abs() < 1e-6);
    }
    
    #[test]
    fn test_blob_to_vector() {
        let engine = VectorEngine { 
            pool: todo!(),
            ai_service: None,
        };
        
        let original = vec![1.5f32, -2.5f32, 3.0f32];
        let mut blob = Vec::new();
        for &val in &original {
            blob.extend_from_slice(&val.to_le_bytes());
        }
        
        let recovered = engine.blob_to_vector(&blob).unwrap();
        assert_eq!(original, recovered);
    }
}