//! Storage abstraction for vector embeddings with multiple backend support

use super::{VectorError, VectorResult, models::*};
use crate::database::DatabasePool;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use std::collections::HashMap;
use std::sync::Arc;

/// Trait for vector storage backends
#[async_trait]
pub trait StorageBackend: Send + Sync {
    /// Store a single embedding
    async fn store_embedding(&self, embedding: &VectorEmbedding) -> VectorResult<()>;
    
    /// Store a batch of embeddings efficiently
    async fn store_batch(&self, batch: &EmbeddingBatch) -> VectorResult<()> {
        // Default implementation: store individually
        for embedding in &batch.embeddings {
            self.store_embedding(embedding).await?;
        }
        Ok(())
    }
    
    /// Retrieve embedding by ID
    async fn get_embedding(&self, id: &str) -> VectorResult<Option<VectorEmbedding>>;
    
    /// Retrieve embeddings by entry ID
    async fn get_embeddings_for_entry(&self, entry_id: &str) -> VectorResult<Vec<VectorEmbedding>>;
    
    /// Search for similar embeddings
    async fn search_similar(
        &self,
        query: &VectorQuery,
    ) -> VectorResult<Vec<VectorSearchResult>>;
    
    /// Delete embedding by ID
    async fn delete_embedding(&self, id: &str) -> VectorResult<bool>;
    
    /// Delete all embeddings for an entry
    async fn delete_embeddings_for_entry(&self, entry_id: &str) -> VectorResult<usize>;
    
    /// Get storage statistics
    async fn get_stats(&self) -> VectorResult<StorageStats>;
    
    /// Optimize storage (compact, reindex, etc.)
    async fn optimize(&self) -> VectorResult<()>;
}

/// Storage statistics
#[derive(Debug, Clone)]
pub struct StorageStats {
    pub total_embeddings: u64,
    pub total_dimensions: u64,
    pub storage_size_mb: f32,
    pub avg_vector_size: f32,
    pub model_distribution: HashMap<String, u64>,
    pub type_distribution: HashMap<String, u64>,
    pub oldest_embedding: Option<DateTime<Utc>>,
    pub newest_embedding: Option<DateTime<Utc>>,
}

/// SQLite-based storage backend
pub struct SqliteStorageBackend {
    pool: DatabasePool,
}

impl SqliteStorageBackend {
    /// Create new SQLite storage backend
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }
    
    /// Convert vector to binary blob
    fn vector_to_blob(vector: &[f32]) -> Vec<u8> {
        let mut blob = Vec::with_capacity(vector.len() * 4);
        for &val in vector {
            blob.extend_from_slice(&val.to_le_bytes());
        }
        blob
    }
    
    /// Convert binary blob to vector
    fn blob_to_vector(blob: &[u8]) -> VectorResult<Vec<f32>> {
        if blob.len() % 4 != 0 {
            return Err(VectorError::InvalidVector("Invalid blob size".to_string()));
        }
        
        let mut vector = Vec::with_capacity(blob.len() / 4);
        for chunk in blob.chunks_exact(4) {
            let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
            let float_val = f32::from_le_bytes(bytes);
            if !float_val.is_finite() {
                return Err(VectorError::InvalidVector(
                    format!("Non-finite value in blob: {}", float_val)
                ));
            }
            vector.push(float_val);
        }
        
        Ok(vector)
    }
    
    /// Serialize metadata to JSON
    fn serialize_metadata(metadata: &Option<EmbeddingMetadata>) -> VectorResult<Option<String>> {
        metadata.as_ref()
            .map(|m| serde_json::to_string(m))
            .transpose()
            .map_err(|e| VectorError::StorageFailed(format!("Failed to serialize metadata: {}", e)))
    }
    
    /// Deserialize metadata from JSON
    fn deserialize_metadata(json: Option<&str>) -> VectorResult<Option<EmbeddingMetadata>> {
        json.map(|j| serde_json::from_str(j))
            .transpose()
            .map_err(|e| VectorError::StorageFailed(format!("Failed to deserialize metadata: {}", e)))
    }
}

#[async_trait]
impl StorageBackend for SqliteStorageBackend {
    async fn store_embedding(&self, embedding: &VectorEmbedding) -> VectorResult<()> {
        let blob = Self::vector_to_blob(&embedding.vector);
        let metadata_json = Self::serialize_metadata(&embedding.metadata)?;
        
        let sql = r#"
            INSERT OR REPLACE INTO vector_embeddings (
                id, entry_id, vector_blob, model, embedding_type, 
                source_text, dimensions, created_at, metadata_json
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#;
        
        // Extract entry_id from embedding.id (assuming format: entry_id:embedding_type)
        let entry_id = embedding.id.split(':').next().unwrap_or(&embedding.id);
        
        sqlx::query(sql)
            .bind(&embedding.id)
            .bind(entry_id)
            .bind(&blob)
            .bind(&embedding.model)
            .bind(&embedding.embedding_type)
            .bind(&embedding.source_text)
            .bind(embedding.dimensions as i32)
            .bind(embedding.created_at)
            .bind(metadata_json)
            .execute(&self.pool)
            .await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to store embedding: {}", e)))?;
        
        Ok(())
    }
    
    async fn store_batch(&self, batch: &EmbeddingBatch) -> VectorResult<()> {
        let mut tx = self.pool.begin().await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to start transaction: {}", e)))?;
        
        let sql = r#"
            INSERT OR REPLACE INTO vector_embeddings (
                id, entry_id, vector_blob, model, embedding_type, 
                source_text, dimensions, created_at, metadata_json
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#;
        
        for embedding in &batch.embeddings {
            let blob = Self::vector_to_blob(&embedding.vector);
            let metadata_json = Self::serialize_metadata(&embedding.metadata)?;
            let entry_id = embedding.id.split(':').next().unwrap_or(&embedding.id);
            
            sqlx::query(sql)
                .bind(&embedding.id)
                .bind(entry_id)
                .bind(&blob)
                .bind(&embedding.model)
                .bind(&embedding.embedding_type)
                .bind(&embedding.source_text)
                .bind(embedding.dimensions as i32)
                .bind(embedding.created_at)
                .bind(metadata_json)
                .execute(&mut *tx)
                .await
                .map_err(|e| VectorError::StorageFailed(format!("Failed to store embedding in batch: {}", e)))?;
        }
        
        tx.commit().await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to commit batch: {}", e)))?;
        
        Ok(())
    }
    
    async fn get_embedding(&self, id: &str) -> VectorResult<Option<VectorEmbedding>> {
        let sql = r#"
            SELECT id, entry_id, vector_blob, model, embedding_type, 
                   source_text, dimensions, created_at, metadata_json
            FROM vector_embeddings 
            WHERE id = ?
        "#;
        
        let row = sqlx::query(sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to get embedding: {}", e)))?;
        
        if let Some(row) = row {
            let vector_blob: Vec<u8> = row.try_get("vector_blob")
                .map_err(|e| VectorError::StorageFailed(format!("Failed to get vector blob: {}", e)))?;
            let vector = Self::blob_to_vector(&vector_blob)?;
            
            let metadata = Self::deserialize_metadata(
                row.try_get::<Option<String>, _>("metadata_json")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get metadata: {}", e)))?
                    .as_deref()
            )?;
            
            let embedding = VectorEmbedding {
                id: row.try_get("id")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get id: {}", e)))?,
                vector,
                model: row.try_get("model")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get model: {}", e)))?,
                embedding_type: row.try_get("embedding_type")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get embedding_type: {}", e)))?,
                source_text: row.try_get("source_text")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get source_text: {}", e)))?,
                created_at: row.try_get("created_at")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get created_at: {}", e)))?,
                dimensions: row.try_get::<i32, _>("dimensions")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get dimensions: {}", e)))?
                    as usize,
                metadata,
            };
            
            Ok(Some(embedding))
        } else {
            Ok(None)
        }
    }
    
    async fn get_embeddings_for_entry(&self, entry_id: &str) -> VectorResult<Vec<VectorEmbedding>> {
        let sql = r#"
            SELECT id, entry_id, vector_blob, model, embedding_type, 
                   source_text, dimensions, created_at, metadata_json
            FROM vector_embeddings 
            WHERE entry_id = ?
            ORDER BY created_at DESC
        "#;
        
        let rows = sqlx::query(sql)
            .bind(entry_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to get embeddings for entry: {}", e)))?;
        
        let mut embeddings = Vec::new();
        
        for row in rows {
            let vector_blob: Vec<u8> = row.try_get("vector_blob")
                .map_err(|e| VectorError::StorageFailed(format!("Failed to get vector blob: {}", e)))?;
            let vector = Self::blob_to_vector(&vector_blob)?;
            
            let metadata = Self::deserialize_metadata(
                row.try_get::<Option<String>, _>("metadata_json")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get metadata: {}", e)))?
                    .as_deref()
            )?;
            
            let embedding = VectorEmbedding {
                id: row.try_get("id")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get id: {}", e)))?,
                vector,
                model: row.try_get("model")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get model: {}", e)))?,
                embedding_type: row.try_get("embedding_type")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get embedding_type: {}", e)))?,
                source_text: row.try_get("source_text")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get source_text: {}", e)))?,
                created_at: row.try_get("created_at")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get created_at: {}", e)))?,
                dimensions: row.try_get::<i32, _>("dimensions")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get dimensions: {}", e)))?
                    as usize,
                metadata,
            };
            
            embeddings.push(embedding);
        }
        
        Ok(embeddings)
    }
    
    async fn search_similar(
        &self,
        query: &VectorQuery,
    ) -> VectorResult<Vec<VectorSearchResult>> {
        // Build base SQL query
        let mut sql = String::from(r#"
            SELECT id, entry_id, vector_blob, model, embedding_type, 
                   source_text, dimensions, created_at, metadata_json
            FROM vector_embeddings 
            WHERE 1=1
        "#);
        
        let mut conditions = Vec::new();
        
        // Apply filters
        if let Some(ref filters) = query.filters {
            if let Some(ref types) = filters.embedding_types {
                if !types.is_empty() {
                    let placeholders = types.iter().map(|_| "?").collect::<Vec<_>>().join(",");
                    conditions.push(format!("embedding_type IN ({})", placeholders));
                }
            }
            
            if let Some(ref models) = filters.models {
                if !models.is_empty() {
                    let placeholders = models.iter().map(|_| "?").collect::<Vec<_>>().join(",");
                    conditions.push(format!("model IN ({})", placeholders));
                }
            }
            
            if let Some(ref date_range) = filters.date_range {
                if let Some(start) = date_range.start {
                    conditions.push("created_at >= ?".to_string());
                }
                if let Some(end) = date_range.end {
                    conditions.push("created_at <= ?".to_string());
                }
            }
            
            if let Some(min_quality) = filters.min_quality {
                conditions.push("JSON_EXTRACT(metadata_json, '$.quality_score') >= ?".to_string());
            }
        }
        
        // Add conditions to SQL
        for condition in conditions {
            sql.push_str(" AND ");
            sql.push_str(&condition);
        }
        
        sql.push_str(" ORDER BY created_at DESC");
        
        // Execute query (we'll compute similarity in memory for now)
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to search embeddings: {}", e)))?;
        
        let mut results = Vec::new();
        
        for row in rows {
            let vector_blob: Vec<u8> = row.try_get("vector_blob")
                .map_err(|e| VectorError::StorageFailed(format!("Failed to get vector blob: {}", e)))?;
            let vector = Self::blob_to_vector(&vector_blob)?;
            
            // Calculate similarity based on metric
            let (similarity, distance) = match query.metric {
                SimilarityMetric::Cosine => {
                    let sim = cosine_similarity(&query.vector, &vector);
                    (sim, 1.0 - sim)
                },
                SimilarityMetric::Euclidean => {
                    let dist = euclidean_distance(&query.vector, &vector);
                    let sim = 1.0 / (1.0 + dist);
                    (sim, dist)
                },
                SimilarityMetric::DotProduct => {
                    let sim = dot_product(&query.vector, &vector);
                    (sim, -sim) // Distance is negative similarity
                },
                _ => {
                    // Fallback to cosine
                    let sim = cosine_similarity(&query.vector, &vector);
                    (sim, 1.0 - sim)
                }
            };
            
            // Apply threshold
            if similarity < query.threshold {
                continue;
            }
            
            let metadata = Self::deserialize_metadata(
                row.try_get::<Option<String>, _>("metadata_json")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get metadata: {}", e)))?
                    .as_deref()
            )?;
            
            let embedding = VectorEmbedding {
                id: row.try_get("id")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get id: {}", e)))?,
                vector,
                model: row.try_get("model")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get model: {}", e)))?,
                embedding_type: row.try_get("embedding_type")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get embedding_type: {}", e)))?,
                source_text: row.try_get("source_text")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get source_text: {}", e)))?,
                created_at: row.try_get("created_at")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get created_at: {}", e)))?,
                dimensions: row.try_get::<i32, _>("dimensions")
                    .map_err(|e| VectorError::StorageFailed(format!("Failed to get dimensions: {}", e)))?
                    as usize,
                metadata,
            };
            
            results.push(VectorSearchResult {
                embedding,
                similarity,
                distance,
                rank: 0, // Will be set after sorting
            });
        }
        
        // Sort by similarity (descending) and assign ranks
        results.sort_by(|a, b| b.similarity.partial_cmp(&a.similarity).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(query.limit);
        
        for (i, result) in results.iter_mut().enumerate() {
            result.rank = i + 1;
        }
        
        Ok(results)
    }
    
    async fn delete_embedding(&self, id: &str) -> VectorResult<bool> {
        let sql = "DELETE FROM vector_embeddings WHERE id = ?";
        
        let result = sqlx::query(sql)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to delete embedding: {}", e)))?;
        
        Ok(result.rows_affected() > 0)
    }
    
    async fn delete_embeddings_for_entry(&self, entry_id: &str) -> VectorResult<usize> {
        let sql = "DELETE FROM vector_embeddings WHERE entry_id = ?";
        
        let result = sqlx::query(sql)
            .bind(entry_id)
            .execute(&self.pool)
            .await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to delete embeddings for entry: {}", e)))?;
        
        Ok(result.rows_affected() as usize)
    }
    
    async fn get_stats(&self) -> VectorResult<StorageStats> {
        let sql = r#"
            SELECT 
                COUNT(*) as total_embeddings,
                SUM(dimensions) as total_dimensions,
                AVG(LENGTH(vector_blob)) as avg_vector_size,
                MIN(created_at) as oldest,
                MAX(created_at) as newest
            FROM vector_embeddings
        "#;
        
        let row = sqlx::query(sql)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| VectorError::StorageFailed(format!("Failed to get stats: {}", e)))?;
        
        let total_embeddings: i64 = row.try_get("total_embeddings").unwrap_or(0);
        let total_dimensions: i64 = row.try_get("total_dimensions").unwrap_or(0);
        let avg_vector_size: f32 = row.try_get("avg_vector_size").unwrap_or(0.0);
        let oldest: Option<DateTime<Utc>> = row.try_get("oldest").ok();
        let newest: Option<DateTime<Utc>> = row.try_get("newest").ok();
        
        // Get model distribution
        let model_sql = "SELECT model, COUNT(*) as count FROM vector_embeddings GROUP BY model";
        let model_rows = sqlx::query(model_sql).fetch_all(&self.pool).await.unwrap_or_default();
        let mut model_distribution = HashMap::new();
        for row in model_rows {
            let model: String = row.try_get("model").unwrap_or_default();
            let count: i64 = row.try_get("count").unwrap_or(0);
            model_distribution.insert(model, count as u64);
        }
        
        // Get type distribution
        let type_sql = "SELECT embedding_type, COUNT(*) as count FROM vector_embeddings GROUP BY embedding_type";
        let type_rows = sqlx::query(type_sql).fetch_all(&self.pool).await.unwrap_or_default();
        let mut type_distribution = HashMap::new();
        for row in type_rows {
            let embedding_type: String = row.try_get("embedding_type").unwrap_or_default();
            let count: i64 = row.try_get("count").unwrap_or(0);
            type_distribution.insert(embedding_type, count as u64);
        }
        
        Ok(StorageStats {
            total_embeddings: total_embeddings as u64,
            total_dimensions: total_dimensions as u64,
            storage_size_mb: (total_embeddings as f32 * avg_vector_size) / (1024.0 * 1024.0),
            avg_vector_size,
            model_distribution,
            type_distribution,
            oldest_embedding: oldest,
            newest_embedding: newest,
        })
    }
    
    async fn optimize(&self) -> VectorResult<()> {
        // Run SQLite optimization commands
        let commands = vec![
            "PRAGMA optimize",
            "VACUUM",
            "ANALYZE vector_embeddings",
        ];
        
        for cmd in commands {
            sqlx::query(cmd)
                .execute(&self.pool)
                .await
                .map_err(|e| VectorError::StorageFailed(format!("Failed to optimize: {}", e)))?;
        }
        
        Ok(())
    }
}

/// Vector storage manager
pub struct VectorStorage {
    backend: Arc<dyn StorageBackend>,
}

impl VectorStorage {
    /// Create new vector storage with SQLite backend
    pub fn new_sqlite(pool: DatabasePool) -> Self {
        Self {
            backend: Arc::new(SqliteStorageBackend::new(pool)),
        }
    }
    
    /// Create with custom backend
    pub fn new_with_backend(backend: Arc<dyn StorageBackend>) -> Self {
        Self { backend }
    }
    
    /// Store embedding
    pub async fn store(&self, embedding: &VectorEmbedding) -> VectorResult<()> {
        self.backend.store_embedding(embedding).await
    }
    
    /// Store batch
    pub async fn store_batch(&self, batch: &EmbeddingBatch) -> VectorResult<()> {
        self.backend.store_batch(batch).await
    }
    
    /// Get embedding by ID
    pub async fn get(&self, id: &str) -> VectorResult<Option<VectorEmbedding>> {
        self.backend.get_embedding(id).await
    }
    
    /// Search similar embeddings
    pub async fn search(&self, query: &VectorQuery) -> VectorResult<Vec<VectorSearchResult>> {
        self.backend.search_similar(query).await
    }
    
    /// Get storage statistics
    pub async fn stats(&self) -> VectorResult<StorageStats> {
        self.backend.get_stats().await
    }
    
    /// Get embeddings for entry
    pub async fn get_embeddings_for_entry(&self, entry_id: &str) -> VectorResult<Vec<VectorEmbedding>> {
        self.backend.get_embeddings_for_entry(entry_id).await
    }
    
    /// Delete embedding by ID
    pub async fn delete_embedding(&self, id: &str) -> VectorResult<bool> {
        self.backend.delete_embedding(id).await
    }
    
    /// Optimize storage
    pub async fn optimize(&self) -> VectorResult<()> {
        self.backend.optimize().await
    }
    
    /// Delete embeddings for entry
    pub async fn delete_embeddings_for_entry(&self, entry_id: &str) -> VectorResult<usize> {
        self.backend.delete_embeddings_for_entry(entry_id).await
    }
}

// Helper functions for similarity calculations
fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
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

fn euclidean_distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return f32::INFINITY;
    }
    
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}

fn dot_product(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}