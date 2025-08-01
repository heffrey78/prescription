//! Database indexing optimization and management
//! 
//! Provides intelligent index management, query analysis, and performance 
//! optimization for search operations.

use super::DatabasePool;
use sqlx::Row;
use std::collections::HashMap;
use serde::{Serialize, Deserialize};

/// Index performance statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexStats {
    pub index_name: String,
    pub table_name: String,
    pub usage_count: u64,
    pub last_used: Option<chrono::DateTime<chrono::Utc>>,
    pub size_pages: i64,
    pub size_bytes: i64,
    pub scan_ratio: f32, // Ratio of scans vs seeks
    pub is_unique: bool,
    pub columns: Vec<String>,
}

/// Query execution plan analysis
#[derive(Debug, Clone, Serialize)]
pub struct QueryPlan {
    pub query: String,
    pub execution_time_ms: f32,
    pub uses_indexes: Vec<String>,
    pub table_scans: Vec<String>,
    pub suggested_indexes: Vec<String>,
    pub optimization_score: f32, // 0.0 = needs optimization, 1.0 = optimal
}

/// Index optimization recommendations
#[derive(Debug, Clone, Serialize)]
pub struct IndexRecommendation {
    pub index_name: String,
    pub table_name: String,
    pub columns: Vec<String>,
    pub reason: String,
    pub estimated_performance_gain: f32,
    pub priority: IndexPriority,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum IndexPriority {
    Critical,   // Severe performance impact
    High,       // Significant improvement
    Medium,     // Moderate improvement  
    Low,        // Minor optimization
}

/// Database indexing manager
pub struct IndexingManager {
    pool: DatabasePool,
    stats: HashMap<String, IndexStats>,
}

impl IndexingManager {
    pub fn new(pool: DatabasePool) -> Self {
        Self {
            pool,
            stats: HashMap::new(),
        }
    }

    /// Initialize optimized indexes for search performance
    pub async fn initialize_search_indexes(&self) -> Result<Vec<String>, sqlx::Error> {
        let mut created_indexes = Vec::new();

        // Create optimized search indexes
        let search_indexes = vec![
            // Compound index for common entry queries
            ("idx_entries_status_updated", "entries", "is_deleted, is_archived, updated_at DESC"),
            
            // Index for word count filtering
            ("idx_entries_word_count", "entries", "word_count"),
            
            // Index for character count filtering  
            ("idx_entries_character_count", "entries", "character_count"),
            
            // Compound index for content hash lookups
            ("idx_entries_hash_path", "entries", "content_hash, content_path"),
            
            // Index for tag searches
            ("idx_entry_tags_composite", "entry_tags", "tag_id, entry_id"),
            
            // Index for reverse tag lookups
            ("idx_entry_tags_entry", "entry_tags", "entry_id, tag_id"),
            
            // Index for tag hierarchy queries
            ("idx_tags_parent", "tags", "parent_id, name"),
        ];

        for (index_name, table_name, columns) in search_indexes {
            let sql = format!(
                "CREATE INDEX IF NOT EXISTS {} ON {} ({})",
                index_name, table_name, columns
            );
            
            match sqlx::query(&sql).execute(&self.pool).await {
                Ok(_) => {
                    log::info!("Created index: {}", index_name);
                    created_indexes.push(index_name.to_string());
                }
                Err(e) => {
                    log::warn!("Failed to create index {}: {}", index_name, e);
                }
            }
        }

        // Create FTS5 table for full-text search if not exists
        self.ensure_fts_table().await?;

        Ok(created_indexes)
    }

    /// Ensure FTS5 table is properly configured
    async fn ensure_fts_table(&self) -> Result<(), sqlx::Error> {
        // Drop existing triggers first (to avoid conflicts)
        let old_triggers = vec![
            "entries_fts_insert",
            "entries_fts_delete", 
            "entries_fts_update"
        ];
        
        for trigger_name in old_triggers {
            let drop_sql = format!("DROP TRIGGER IF EXISTS {}", trigger_name);
            sqlx::query(&drop_sql).execute(&self.pool).await?;
            log::info!("Dropped old trigger: {}", trigger_name);
        }
        
        // Drop existing FTS5 table if it exists (to handle schema changes)
        sqlx::query("DROP TABLE IF EXISTS entries_fts").execute(&self.pool).await?;
        log::info!("Dropped existing FTS5 table");
        
        // Create FTS5 table for entry content with external content mode
        // Since entries uses TEXT id, we cannot use content_rowid mapping
        let fts_sql = r#"
            CREATE VIRTUAL TABLE IF NOT EXISTS entries_fts USING fts5(
                entry_id UNINDEXED,
                title,
                content,
                tags
            )
        "#;
        
        sqlx::query(fts_sql).execute(&self.pool).await?;

        // Create triggers to keep FTS5 in sync - using entry_id instead of rowid
        let triggers = vec![
            r#"
            CREATE TRIGGER IF NOT EXISTS entries_fts_insert AFTER INSERT ON entries BEGIN
                INSERT INTO entries_fts(entry_id, title, content, tags) 
                VALUES (new.id, new.title, '', '');
            END
            "#,
            r#"
            CREATE TRIGGER IF NOT EXISTS entries_fts_delete AFTER DELETE ON entries BEGIN
                DELETE FROM entries_fts WHERE entry_id = old.id;
            END
            "#,
            r#"
            CREATE TRIGGER IF NOT EXISTS entries_fts_update AFTER UPDATE ON entries BEGIN
                UPDATE entries_fts SET title = new.title WHERE entry_id = new.id;
            END
            "#,
        ];

        for trigger_sql in triggers {
            sqlx::query(trigger_sql).execute(&self.pool).await?;
        }

        Ok(())
    }

    /// Analyze query performance and suggest optimizations
    pub async fn analyze_query(&self, query: &str) -> Result<QueryPlan, sqlx::Error> {
        let start_time = std::time::Instant::now();
        
        // Get query plan
        let plan_sql = format!("EXPLAIN QUERY PLAN {}", query);
        let plan_rows = sqlx::query(&plan_sql)
            .fetch_all(&self.pool)
            .await?;

        let execution_time = start_time.elapsed().as_millis() as f32;

        let mut uses_indexes = Vec::new();
        let mut table_scans = Vec::new();
        let mut suggested_indexes = Vec::new();

        // Analyze execution plan
        for row in plan_rows {
            let detail: String = row.get("detail");
            
            if detail.contains("USING INDEX") {
                // Extract index name
                if let Some(start) = detail.find("USING INDEX ") {
                    let index_part = &detail[start + 12..];
                    if let Some(end) = index_part.find(' ') {
                        uses_indexes.push(index_part[..end].to_string());
                    } else {
                        uses_indexes.push(index_part.to_string());
                    }
                }
            } else if detail.contains("SCAN TABLE") {
                // Extract table name
                if let Some(start) = detail.find("SCAN TABLE ") {
                    let table_part = &detail[start + 11..];
                    if let Some(end) = table_part.find(' ') {
                        table_scans.push(table_part[..end].to_string());
                    } else {
                        table_scans.push(table_part.to_string());
                    }
                }
            }
        }

        // Suggest optimizations for table scans
        for table in &table_scans {
            if table == "entries" {
                suggested_indexes.push("Consider adding index on frequently filtered columns".to_string());
            } else if table == "entry_tags" {
                suggested_indexes.push("Consider composite index on (tag_id, entry_id)".to_string());
            }
        }

        // Calculate optimization score
        let optimization_score = if table_scans.is_empty() && !uses_indexes.is_empty() {
            1.0 // Optimal - using indexes, no table scans
        } else if table_scans.is_empty() {
            0.8 // Good - no table scans
        } else if uses_indexes.is_empty() {
            0.2 // Poor - only table scans
        } else {
            0.5 // Mixed - some indexes, some scans
        };

        Ok(QueryPlan {
            query: query.to_string(),
            execution_time_ms: execution_time,
            uses_indexes,
            table_scans,
            suggested_indexes,
            optimization_score,
        })
    }

    /// Get comprehensive index statistics
    pub async fn get_index_stats(&self) -> Result<Vec<IndexStats>, sqlx::Error> {
        let mut stats = Vec::new();

        // Get all indexes
        let indexes_sql = r#"
            SELECT 
                name as index_name,
                tbl_name as table_name,
                sql
            FROM sqlite_master 
            WHERE type = 'index' 
            AND name NOT LIKE 'sqlite_%'
            ORDER BY tbl_name, name
        "#;

        let index_rows = sqlx::query(indexes_sql)
            .fetch_all(&self.pool)
            .await?;

        for row in index_rows {
            let index_name: String = row.get("index_name");
            let table_name: String = row.get("table_name");
            let sql: Option<String> = row.get("sql");

            // Get index size information
            let size_info = self.get_index_size(&index_name).await?;
            
            // Parse columns from SQL (simplified)
            let columns = if let Some(ref sql_text) = sql {
                self.parse_index_columns(sql_text)
            } else {
                vec![]
            };

            let index_stat = IndexStats {
                index_name: index_name.clone(),
                table_name,
                usage_count: 0, // Would need query log analysis for real usage stats
                last_used: None,
                size_pages: size_info.0,
                size_bytes: size_info.1,
                scan_ratio: 0.0, // Would need runtime statistics
                is_unique: sql.as_ref().map_or(false, |s| s.contains("UNIQUE")),
                columns,
            };

            stats.push(index_stat);
        }

        Ok(stats)
    }

    /// Get size information for an index
    async fn get_index_size(&self, index_name: &str) -> Result<(i64, i64), sqlx::Error> {
        // Use PRAGMA to get page count (approximate)
        let page_count_sql = format!("PRAGMA page_count");
        let page_size_sql = format!("PRAGMA page_size");
        
        let page_count: i64 = sqlx::query_scalar(&page_count_sql)
            .fetch_one(&self.pool)
            .await
            .unwrap_or(0);
            
        let page_size: i64 = sqlx::query_scalar(&page_size_sql)
            .fetch_one(&self.pool)
            .await
            .unwrap_or(4096);

        // Estimate index size (this is approximate)
        let estimated_pages = page_count / 10; // Rough estimate
        let estimated_bytes = estimated_pages * page_size;

        Ok((estimated_pages, estimated_bytes))
    }

    /// Parse column names from CREATE INDEX SQL
    fn parse_index_columns(&self, sql: &str) -> Vec<String> {
        let mut columns = Vec::new();
        
        // Find the part between parentheses
        if let Some(start) = sql.find('(') {
            if let Some(end) = sql.rfind(')') {
                let columns_str = &sql[start + 1..end];
                
                // Split by comma and clean up
                for column in columns_str.split(',') {
                    let clean_column = column.trim()
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_string();
                    
                    if !clean_column.is_empty() {
                        columns.push(clean_column);
                    }
                }
            }
        }
        
        columns
    }

    /// Generate index recommendations based on query patterns
    pub async fn get_recommendations(&self) -> Result<Vec<IndexRecommendation>, sqlx::Error> {
        let mut recommendations = Vec::new();

        // Analyze missing indexes for common query patterns
        
        // Check if we have proper composite indexes
        let current_indexes = self.get_index_stats().await?;
        let index_names: Vec<String> = current_indexes.iter()
            .map(|idx| idx.index_name.clone())
            .collect();

        // Recommend filtered search index if missing
        if !index_names.iter().any(|name| name.contains("status_updated")) {
            recommendations.push(IndexRecommendation {
                index_name: "idx_entries_search_optimized".to_string(),
                table_name: "entries".to_string(),
                columns: vec!["is_deleted".to_string(), "is_archived".to_string(), "updated_at".to_string()],
                reason: "Optimize common search queries that filter by status and sort by date".to_string(),
                estimated_performance_gain: 0.7,
                priority: IndexPriority::High,
            });
        }

        // Recommend tag search optimization
        if !index_names.iter().any(|name| name.contains("entry_tags_composite")) {
            recommendations.push(IndexRecommendation {
                index_name: "idx_entry_tags_search".to_string(),
                table_name: "entry_tags".to_string(),
                columns: vec!["tag_id".to_string(), "entry_id".to_string()],
                reason: "Optimize tag-based filtering and entry lookup performance".to_string(),
                estimated_performance_gain: 0.6,
                priority: IndexPriority::Medium,
            });
        }

        // Recommend content search index
        recommendations.push(IndexRecommendation {
            index_name: "idx_entries_content_meta".to_string(),
            table_name: "entries".to_string(),
            columns: vec!["word_count".to_string(), "character_count".to_string(), "content_hash".to_string()],
            reason: "Optimize content-based filtering by size and hash lookups".to_string(),
            estimated_performance_gain: 0.4,
            priority: IndexPriority::Low,
        });

        Ok(recommendations)
    }

    /// Apply recommended optimizations
    pub async fn apply_recommendation(&self, recommendation: &IndexRecommendation) -> Result<bool, sqlx::Error> {
        let columns_str = recommendation.columns.join(", ");
        let sql = format!(
            "CREATE INDEX IF NOT EXISTS {} ON {} ({})",
            recommendation.index_name,
            recommendation.table_name,
            columns_str
        );

        match sqlx::query(&sql).execute(&self.pool).await {
            Ok(_) => {
                log::info!("Applied index optimization: {}", recommendation.index_name);
                Ok(true)
            }
            Err(e) => {
                log::error!("Failed to apply index {}: {}", recommendation.index_name, e);
                Err(e)
            }
        }
    }

    /// Update statistics after database changes
    pub async fn update_statistics(&self) -> Result<(), sqlx::Error> {
        // Update SQLite statistics
        sqlx::query("ANALYZE").execute(&self.pool).await?;
        
        log::info!("Updated database statistics");
        Ok(())
    }

    /// Get query performance report
    pub async fn get_performance_report(&self) -> Result<PerformanceReport, sqlx::Error> {
        let index_stats = self.get_index_stats().await?;
        let recommendations = self.get_recommendations().await?;
        
        let total_index_size: i64 = index_stats.iter().map(|idx| idx.size_bytes).sum();
        let total_indexes = index_stats.len();
        let critical_recommendations = recommendations.iter()
            .filter(|rec| rec.priority == IndexPriority::Critical)
            .count();

        Ok(PerformanceReport {
            total_indexes,
            total_index_size_mb: total_index_size as f32 / (1024.0 * 1024.0),
            recommendations_count: recommendations.len(),
            critical_recommendations_count: critical_recommendations,
            index_stats,
            recommendations,
        })
    }
}

/// Comprehensive performance report
#[derive(Debug, Clone, Serialize)]
pub struct PerformanceReport {
    pub total_indexes: usize,
    pub total_index_size_mb: f32,
    pub recommendations_count: usize,
    pub critical_recommendations_count: usize,
    pub index_stats: Vec<IndexStats>,
    pub recommendations: Vec<IndexRecommendation>,
}

/// Initialize indexing system
pub async fn initialize_indexing(pool: &DatabasePool) -> Result<(), sqlx::Error> {
    let indexing_manager = IndexingManager::new(pool.clone());
    
    // Create optimized search indexes
    let created_indexes = indexing_manager.initialize_search_indexes().await?;
    log::info!("Initialized {} search indexes", created_indexes.len());
    
    // Update database statistics
    indexing_manager.update_statistics().await?;
    
    Ok(())
}

/// Get indexing performance report  
pub async fn get_indexing_report(pool: &DatabasePool) -> Result<PerformanceReport, sqlx::Error> {
    let indexing_manager = IndexingManager::new(pool.clone());
    indexing_manager.get_performance_report().await
}