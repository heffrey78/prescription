//! FTS5 full-text search engine implementation

use super::{SearchQuery, SearchResult, SearchError, SearchResultType, SearchSnippet, SnippetType, SearchResultMetadata, highlight_text, extract_snippets};
use crate::database::DatabasePool;
use sqlx::Row;
use std::time::Instant;

/// FTS5 search engine
pub struct FtsEngine {
    pool: DatabasePool,
}

impl FtsEngine {
    /// Create new FTS engine instance
    pub async fn new(pool: DatabasePool) -> Result<Self, SearchError> {
        Ok(Self { pool })
    }
    
    /// Perform FTS5 search
    pub async fn search(&self, query: &SearchQuery) -> Result<Vec<SearchResult>, SearchError> {
        let start_time = Instant::now();
        
        // Build FTS5 query
        let fts_query = self.build_fts_query(&query.query)?;
        
        // Execute search with filters
        let sql = self.build_search_sql(&fts_query, query);
        
        let rows = sqlx::query(&sql)
            .bind(&query.limit)
            .bind(&query.offset)
            .fetch_all(&self.pool)
            .await?;
        
        let mut results = Vec::new();
        
        for row in rows {
            let entry_id: String = row.try_get("id")?;
            let title: String = row.try_get("title")?;
            let content_path: String = row.try_get("content_path")?;
            let created_at: chrono::DateTime<chrono::Utc> = row.try_get("created_at")?;
            let updated_at: chrono::DateTime<chrono::Utc> = row.try_get("updated_at")?;
            let word_count: Option<i32> = row.try_get("word_count").ok();
            let character_count: Option<i32> = row.try_get("character_count").ok();
            let is_archived: bool = row.try_get("is_archived").unwrap_or(false);
            
            // Get FTS5 rank (higher is better, convert to 0-1 score)
            let rank: f64 = row.try_get("rank").unwrap_or(-1.0);
            let score = self.normalize_fts_score(rank);
            
            // Get highlighted snippets from FTS5
            let snippet_text: String = row.try_get("snippet").unwrap_or_default();
            let snippets = self.create_snippets(&snippet_text, &query.query);
            
            // Get tags for this entry
            let tags = self.get_entry_tags(&entry_id).await?;
            
            let result = SearchResult {
                id: entry_id,
                title,
                content_path,
                score,
                result_type: SearchResultType::KeywordMatch,
                snippets,
                metadata: SearchResultMetadata {
                    created_at,
                    updated_at,
                    word_count,
                    character_count,
                    tags,
                    is_archived,
                },
            };
            
            results.push(result);
        }
        
        // Sort by score descending
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        
        Ok(results)
    }
    
    /// Get search suggestions based on partial query
    pub async fn suggest(&self, partial_query: &str, limit: i32) -> Result<Vec<String>, SearchError> {
        // Simple suggestion based on existing titles and content
        let sql = r#"
            SELECT DISTINCT 
                CASE 
                    WHEN title LIKE ?1 THEN title
                    ELSE NULL
                END as suggestion
            FROM entries 
            WHERE title LIKE ?1 
                AND is_deleted = FALSE
                AND suggestion IS NOT NULL
            ORDER BY title
            LIMIT ?2
        "#;
        
        let pattern = format!("{}%", partial_query);
        let rows = sqlx::query(sql)
            .bind(&pattern)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;
        
        let suggestions = rows.into_iter()
            .filter_map(|row| row.try_get::<String, _>("suggestion").ok())
            .collect();
        
        Ok(suggestions)
    }
    
    /// Get tag facets for filtering
    pub async fn get_tag_facets(&self, _query: &SearchQuery) -> Result<Vec<String>, SearchError> {
        let sql = r#"
            SELECT DISTINCT t.name
            FROM tags t
            JOIN entry_tags et ON t.id = et.tag_id
            JOIN entries e ON et.entry_id = e.id
            WHERE e.is_deleted = FALSE
            ORDER BY t.name
            LIMIT 50
        "#;
        
        let rows = sqlx::query(sql)
            .fetch_all(&self.pool)
            .await?;
        
        let tags = rows.into_iter()
            .filter_map(|row| row.try_get::<String, _>("name").ok())
            .collect();
        
        Ok(tags)
    }
    
    /// Get date facets for filtering
    pub async fn get_date_facets(&self, _query: &SearchQuery) -> Result<Vec<String>, SearchError> {
        let sql = r#"
            SELECT DISTINCT 
                strftime('%Y-%m', created_at) as date_facet
            FROM entries 
            WHERE is_deleted = FALSE
            ORDER BY date_facet DESC
            LIMIT 24
        "#;
        
        let rows = sqlx::query(sql)
            .fetch_all(&self.pool)
            .await?;
        
        let dates = rows.into_iter()
            .filter_map(|row| row.try_get::<String, _>("date_facet").ok())
            .collect();
        
        Ok(dates)
    }
    
    /// Build FTS5 query string with proper escaping
    fn build_fts_query(&self, query: &str) -> Result<String, SearchError> {
        let query = query.trim();
        
        if query.is_empty() {
            return Err(SearchError::QueryParseError("Empty query".to_string()));
        }
        
        // Handle quoted phrases
        if query.starts_with('"') && query.ends_with('"') {
            return Ok(query.to_string());
        }
        
        // Handle boolean operators
        if query.contains(" AND ") || query.contains(" OR ") || query.contains(" NOT ") {
            return Ok(query.to_string());
        }
        
        // Default: treat as phrase search with wildcards
        let terms: Vec<&str> = query.split_whitespace().collect();
        
        if terms.len() == 1 {
            // Single term - add wildcard for prefix matching
            Ok(format!("{}*", terms[0]))
        } else {
            // Multiple terms - create phrase or AND query
            Ok(terms.join(" AND "))
        }
    }
    
    /// Build complete SQL query with filters
    fn build_search_sql(&self, fts_query: &str, query: &SearchQuery) -> String {
        let mut sql = format!(r#"
            SELECT 
                e.id,
                e.title,
                e.content_path,
                e.created_at,
                e.updated_at,
                e.word_count,
                e.character_count,
                e.is_archived,
                fts.rank,
                snippet(entries_fts, 1, '<mark>', '</mark>', '...', 64) as snippet
            FROM entries e
            JOIN entries_fts fts ON e.rowid = fts.rowid
            WHERE entries_fts MATCH '{}'
                AND e.is_deleted = FALSE
        "#, fts_query);
        
        // Add archive filter
        if !query.include_archived {
            sql.push_str(" AND e.is_archived = FALSE");
        }
        
        // Add tag filters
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
            
            // Add word count filters
            if let Some(min_words) = filters.min_words {
                sql.push_str(&format!(" AND e.word_count >= {}", min_words));
            }
            if let Some(max_words) = filters.max_words {
                sql.push_str(&format!(" AND e.word_count <= {}", max_words));
            }
        }
        
        sql.push_str(" ORDER BY fts.rank DESC");
        sql.push_str(" LIMIT ? OFFSET ?");
        
        sql
    }
    
    /// Convert FTS5 rank to normalized score (0.0 - 1.0)
    fn normalize_fts_score(&self, rank: f64) -> f32 {
        // FTS5 rank is negative (higher absolute value = better match)
        // Convert to positive score between 0 and 1
        let normalized = 1.0 / (1.0 + (-rank).exp());
        normalized as f32
    }
    
    /// Create search snippets from FTS5 snippet result
    fn create_snippets(&self, snippet_text: &str, query: &str) -> Vec<SearchSnippet> {
        if snippet_text.is_empty() {
            return Vec::new();
        }
        
        vec![SearchSnippet {
            text: snippet_text.to_string(),
            snippet_type: SnippetType::Content,
            offset: 0, // FTS5 doesn't provide exact offset
        }]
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
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_build_fts_query() {
        let engine = FtsEngine { pool: todo!() };
        
        // Test single term
        assert_eq!(engine.build_fts_query("rust").unwrap(), "rust*");
        
        // Test multiple terms
        assert_eq!(engine.build_fts_query("rust programming").unwrap(), "rust AND programming");
        
        // Test quoted phrase
        assert_eq!(engine.build_fts_query("\"exact phrase\"").unwrap(), "\"exact phrase\"");
        
        // Test boolean operators
        assert_eq!(engine.build_fts_query("rust OR python").unwrap(), "rust OR python");
    }
    
    #[test]
    fn test_normalize_fts_score() {
        let engine = FtsEngine { pool: todo!() };
        
        // Test score normalization
        assert!(engine.normalize_fts_score(-1.0) > 0.0);
        assert!(engine.normalize_fts_score(-1.0) < 1.0);
        assert!(engine.normalize_fts_score(-10.0) < engine.normalize_fts_score(-1.0));
    }
}