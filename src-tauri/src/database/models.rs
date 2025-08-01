//! Database models for Prescription

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Journal entry model
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub content_path: String,
    pub content_hash: String,
    pub folder_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub word_count: Option<i32>,
    pub character_count: Option<i32>,
    pub is_archived: bool,
    pub is_deleted: bool,
    pub is_favorite: bool,
}

/// New entry for creation
#[derive(Debug, Serialize, Deserialize)]
pub struct NewEntry {
    pub title: String,
    pub content_path: String,
    pub content_hash: String,
    pub folder_id: Option<String>,
    pub word_count: Option<i32>,
    pub character_count: Option<i32>,
}

impl NewEntry {
    pub fn into_entry(self) -> Entry {
        let now = Utc::now();
        Entry {
            id: Uuid::new_v4().to_string(),
            title: self.title,
            content_path: self.content_path,
            content_hash: self.content_hash,
            folder_id: self.folder_id,
            created_at: now,
            updated_at: now,
            word_count: self.word_count,
            character_count: self.character_count,
            is_archived: false,
            is_deleted: false,
            is_favorite: false,
        }
    }
}

/// Tag model
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub color: String,
    pub created_at: DateTime<Utc>,
}

/// New tag for creation
#[derive(Debug, Serialize, Deserialize)]
pub struct NewTag {
    pub name: String,
    pub parent_id: Option<String>,
    pub color: Option<String>,
}

impl NewTag {
    pub fn into_tag(self) -> Tag {
        Tag {
            id: Uuid::new_v4().to_string(),
            name: self.name,
            parent_id: self.parent_id,
            color: self.color.unwrap_or_else(|| "#6b7280".to_string()),
            created_at: Utc::now(),
        }
    }
}

/// Folder model
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New folder for creation
#[derive(Debug, Serialize, Deserialize)]
pub struct NewFolder {
    pub name: String,
    pub parent_id: Option<String>,
}

impl NewFolder {
    pub fn into_folder(self) -> Folder {
        let now = Utc::now();
        Folder {
            id: Uuid::new_v4().to_string(),
            name: self.name,
            parent_id: self.parent_id,
            created_at: now,
            updated_at: now,
        }
    }
}

/// Vector embedding model
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Embedding {
    pub id: String,
    pub entry_id: String,
    pub model_name: String,
    pub embedding_type: String,
    pub embedding: Vec<u8>, // BLOB data
    pub dimensions: i32,
    pub created_at: DateTime<Utc>,
}

/// New embedding for creation
#[derive(Debug, Serialize, Deserialize)]
pub struct NewEmbedding {
    pub entry_id: String,
    pub model_name: String,
    pub embedding_type: String,
    pub embedding: Vec<f32>, // Input as f32 vector
    pub dimensions: i32,
}

impl NewEmbedding {
    pub fn into_embedding(self) -> Embedding {
        // Convert f32 vector to bytes for storage
        let embedding_bytes: Vec<u8> = self.embedding
            .iter()
            .flat_map(|&f| f.to_le_bytes().to_vec())
            .collect();

        Embedding {
            id: Uuid::new_v4().to_string(),
            entry_id: self.entry_id,
            model_name: self.model_name,
            embedding_type: self.embedding_type,
            embedding: embedding_bytes,
            dimensions: self.dimensions,
            created_at: Utc::now(),
        }
    }
}

impl Embedding {
    /// Convert stored bytes back to f32 vector
    pub fn to_vector(&self) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
        if self.embedding.len() % 4 != 0 {
            return Err("Invalid embedding data length".into());
        }

        let vector: Vec<f32> = self.embedding
            .chunks_exact(4)
            .map(|chunk| {
                let bytes: [u8; 4] = chunk.try_into().unwrap();
                f32::from_le_bytes(bytes)
            })
            .collect();

        if vector.len() != self.dimensions as usize {
            return Err("Dimension mismatch".into());
        }

        Ok(vector)
    }
}

/// Entry metadata model
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct EntryMetadata {
    pub entry_id: String,
    pub key: String,
    pub value: String,
    pub value_type: String,
}

/// Search result model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub entry: Entry,
    pub relevance_score: f32,
    pub snippet: Option<String>,
    pub matching_tags: Vec<Tag>,
}

/// Vector search result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorSearchResult {
    pub entry_id: String,
    pub similarity_score: f32,
    pub embedding_type: String,
    pub model_name: String,
}