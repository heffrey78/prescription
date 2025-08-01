//! Database operations for Prescription

use super::{models::*, DatabasePool};
use sqlx::{Row, QueryBuilder};
use std::collections::HashMap;
use serde::{Serialize, Deserialize};

/// Entry operations
pub struct EntryOps;

impl EntryOps {
    /// Create a new entry
    pub async fn create(pool: &DatabasePool, new_entry: NewEntry) -> Result<Entry, sqlx::Error> {
        let entry = new_entry.into_entry();
        
        sqlx::query(
            r#"
            INSERT INTO entries (id, title, content_path, content_hash, folder_id, created_at, updated_at, word_count, character_count, is_favorite)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&entry.id)
        .bind(&entry.title)
        .bind(&entry.content_path)
        .bind(&entry.content_hash)
        .bind(&entry.folder_id)
        .bind(&entry.created_at)
        .bind(&entry.updated_at)
        .bind(&entry.word_count)
        .bind(&entry.character_count)
        .bind(&entry.is_favorite)
        .execute(pool)
        .await?;

        Ok(entry)
    }

    /// Get entry by ID
    pub async fn get_by_id(pool: &DatabasePool, id: &str) -> Result<Option<Entry>, sqlx::Error> {
        let entry = sqlx::query_as::<_, Entry>(
            "SELECT * FROM entries WHERE id = ? AND is_deleted = FALSE"
        )
        .bind(id)
        .fetch_optional(pool)
        .await?;

        Ok(entry)
    }

    /// List entries with pagination
    pub async fn list(
        pool: &DatabasePool,
        limit: i32,
        offset: i32,
        include_archived: bool,
    ) -> Result<Vec<Entry>, sqlx::Error> {
        let mut query = QueryBuilder::new(
            "SELECT * FROM entries WHERE is_deleted = FALSE"
        );

        if !include_archived {
            query.push(" AND is_archived = FALSE");
        }

        query.push(" ORDER BY updated_at DESC LIMIT ");
        query.push_bind(limit);
        query.push(" OFFSET ");
        query.push_bind(offset);

        let entries = query
            .build_query_as::<Entry>()
            .fetch_all(pool)
            .await?;

        Ok(entries)
    }

    /// Update entry
    pub async fn update(
        pool: &DatabasePool,
        id: &str,
        title: Option<String>,
        content_path: Option<String>,
        content_hash: Option<String>,
        folder_id: Option<Option<String>>,
        word_count: Option<i32>,
        character_count: Option<i32>,
    ) -> Result<bool, sqlx::Error> {
        let mut query = QueryBuilder::new("UPDATE entries SET updated_at = CURRENT_TIMESTAMP");
        let mut has_updates = false;

        if let Some(title) = title {
            query.push(", title = ");
            query.push_bind(title);
            has_updates = true;
        }

        if let Some(content_path) = content_path {
            query.push(", content_path = ");
            query.push_bind(content_path);
            has_updates = true;
        }

        if let Some(content_hash) = content_hash {
            query.push(", content_hash = ");
            query.push_bind(content_hash);
            has_updates = true;
        }

        if let Some(folder_id) = folder_id {
            query.push(", folder_id = ");
            query.push_bind(folder_id);
            has_updates = true;
        }

        if let Some(word_count) = word_count {
            query.push(", word_count = ");
            query.push_bind(word_count);
            has_updates = true;
        }

        if let Some(character_count) = character_count {
            query.push(", character_count = ");
            query.push_bind(character_count);
            has_updates = true;
        }

        if !has_updates {
            return Ok(false);
        }

        query.push(" WHERE id = ");
        query.push_bind(id);

        let result = query.build().execute(pool).await?;
        Ok(result.rows_affected() > 0)
    }

    /// Soft delete entry
    pub async fn delete(pool: &DatabasePool, id: &str) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE entries SET is_deleted = TRUE, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        )
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Archive/unarchive entry
    pub async fn set_archived(
        pool: &DatabasePool,
        id: &str,
        archived: bool,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE entries SET is_archived = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        )
        .bind(archived)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Full-text search entries
    pub async fn search(
        pool: &DatabasePool,
        query: &str,
        limit: i32,
        offset: i32,
    ) -> Result<Vec<Entry>, sqlx::Error> {
        let entries = sqlx::query_as::<_, Entry>(
            r#"
            SELECT e.* FROM entries e
            JOIN entries_fts fts ON e.id = fts.entry_id
            WHERE entries_fts MATCH ? AND e.is_deleted = FALSE
            ORDER BY rank
            LIMIT ? OFFSET ?
            "#
        )
        .bind(query)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        Ok(entries)
    }

    /// Toggle favorite status of entry
    pub async fn toggle_favorite(
        pool: &DatabasePool,
        id: &str,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE entries SET is_favorite = NOT is_favorite, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        )
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Set favorite status of entry
    pub async fn set_favorite(
        pool: &DatabasePool,
        id: &str,
        is_favorite: bool,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE entries SET is_favorite = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        )
        .bind(is_favorite)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Get favorite entries
    pub async fn get_favorites(
        pool: &DatabasePool,
        limit: i32,
        offset: i32,
    ) -> Result<Vec<Entry>, sqlx::Error> {
        let entries = sqlx::query_as::<_, Entry>(
            r#"
            SELECT * FROM entries 
            WHERE is_favorite = TRUE AND is_deleted = FALSE
            ORDER BY updated_at DESC
            LIMIT ? OFFSET ?
            "#
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        Ok(entries)
    }

    /// Get count of favorite entries
    pub async fn get_favorites_count(pool: &DatabasePool) -> Result<i32, sqlx::Error> {
        let count: (i32,) = sqlx::query_as(
            "SELECT COUNT(*) FROM entries WHERE is_favorite = TRUE AND is_deleted = FALSE"
        )
        .fetch_one(pool)
        .await?;

        Ok(count.0)
    }
}

/// Tag operations
pub struct TagOps;

impl TagOps {
    /// Create a new tag
    pub async fn create(pool: &DatabasePool, new_tag: NewTag) -> Result<Tag, sqlx::Error> {
        let tag = new_tag.into_tag();

        sqlx::query(
            "INSERT INTO tags (id, name, parent_id, color, created_at) VALUES (?, ?, ?, ?, ?)"
        )
        .bind(&tag.id)
        .bind(&tag.name)
        .bind(&tag.parent_id)
        .bind(&tag.color)
        .bind(&tag.created_at)
        .execute(pool)
        .await?;

        Ok(tag)
    }

    /// Get all tags
    pub async fn list(pool: &DatabasePool) -> Result<Vec<Tag>, sqlx::Error> {
        let tags = sqlx::query_as::<_, Tag>("SELECT * FROM tags ORDER BY name")
            .fetch_all(pool)
            .await?;

        Ok(tags)
    }

    /// Add tag to entry
    pub async fn add_to_entry(
        pool: &DatabasePool,
        entry_id: &str,
        tag_id: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT OR IGNORE INTO entry_tags (entry_id, tag_id) VALUES (?, ?)")
            .bind(entry_id)
            .bind(tag_id)
            .execute(pool)
            .await?;

        Ok(())
    }

    /// Remove tag from entry
    pub async fn remove_from_entry(
        pool: &DatabasePool,
        entry_id: &str,
        tag_id: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM entry_tags WHERE entry_id = ? AND tag_id = ?")
            .bind(entry_id)
            .bind(tag_id)
            .execute(pool)
            .await?;

        Ok(())
    }

    /// Get tags for entry
    pub async fn get_for_entry(pool: &DatabasePool, entry_id: &str) -> Result<Vec<Tag>, sqlx::Error> {
        let tags = sqlx::query_as::<_, Tag>(
            r#"
            SELECT t.* FROM tags t
            JOIN entry_tags et ON t.id = et.tag_id
            WHERE et.entry_id = ?
            ORDER BY t.name
            "#
        )
        .bind(entry_id)
        .fetch_all(pool)
        .await?;

        Ok(tags)
    }
}

/// Embedding operations
pub struct EmbeddingOps;

impl EmbeddingOps {
    /// Store embedding for entry
    pub async fn store(
        pool: &DatabasePool,
        new_embedding: NewEmbedding,
    ) -> Result<Embedding, sqlx::Error> {
        let embedding = new_embedding.into_embedding();

        sqlx::query(
            r#"
            INSERT OR REPLACE INTO embeddings 
            (id, entry_id, model_name, embedding_type, embedding, dimensions, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&embedding.id)
        .bind(&embedding.entry_id)
        .bind(&embedding.model_name)
        .bind(&embedding.embedding_type)
        .bind(&embedding.embedding)
        .bind(&embedding.dimensions)
        .bind(&embedding.created_at)
        .execute(pool)
        .await?;

        Ok(embedding)
    }

    /// Get embeddings for entry
    pub async fn get_for_entry(
        pool: &DatabasePool,
        entry_id: &str,
    ) -> Result<Vec<Embedding>, sqlx::Error> {
        let embeddings = sqlx::query_as::<_, Embedding>(
            "SELECT * FROM embeddings WHERE entry_id = ? ORDER BY created_at DESC"
        )
        .bind(entry_id)
        .fetch_all(pool)
        .await?;

        Ok(embeddings)
    }

    /// Basic similarity search (placeholder - will be enhanced with sqlite-vec)
    pub async fn similarity_search(
        pool: &DatabasePool,
        _query_embedding: Vec<f32>,
        _model_name: &str,
        _embedding_type: &str,
        _limit: i32,
    ) -> Result<Vec<VectorSearchResult>, sqlx::Error> {
        // Placeholder implementation
        // This will be replaced with proper vector similarity search
        // using sqlite-vec extension
        
        Ok(vec![])
    }
}

/// Metadata operations
pub struct MetadataOps;

impl MetadataOps {
    /// Set metadata for entry
    pub async fn set(
        pool: &DatabasePool,
        entry_id: &str,
        key: &str,
        value: &str,
        value_type: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT OR REPLACE INTO entry_metadata (entry_id, key, value, value_type)
            VALUES (?, ?, ?, ?)
            "#
        )
        .bind(entry_id)
        .bind(key)
        .bind(value)
        .bind(value_type)
        .execute(pool)
        .await?;

        Ok(())
    }

    /// Get metadata for entry
    pub async fn get_for_entry(
        pool: &DatabasePool,
        entry_id: &str,
    ) -> Result<HashMap<String, EntryMetadata>, sqlx::Error> {
        let metadata_list = sqlx::query_as::<_, EntryMetadata>(
            "SELECT * FROM entry_metadata WHERE entry_id = ?"
        )
        .bind(entry_id)
        .fetch_all(pool)
        .await?;

        let metadata: HashMap<String, EntryMetadata> = metadata_list
            .into_iter()
            .map(|m| (m.key.clone(), m))
            .collect();

        Ok(metadata)
    }
}

/// Folder operations
pub struct FolderOps;

impl FolderOps {
    /// Create a new folder
    pub async fn create(pool: &DatabasePool, new_folder: NewFolder) -> Result<Folder, sqlx::Error> {
        let folder = new_folder.into_folder();
        
        sqlx::query(
            r#"
            INSERT INTO folders (id, name, parent_id, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?)
            "#
        )
        .bind(&folder.id)
        .bind(&folder.name)
        .bind(&folder.parent_id)
        .bind(&folder.created_at)
        .bind(&folder.updated_at)
        .execute(pool)
        .await?;

        Ok(folder)
    }

    /// Get folder by ID
    pub async fn get_by_id(pool: &DatabasePool, id: &str) -> Result<Option<Folder>, sqlx::Error> {
        let folder = sqlx::query_as::<_, Folder>(
            "SELECT * FROM folders WHERE id = ?"
        )
        .bind(id)
        .fetch_optional(pool)
        .await?;

        Ok(folder)
    }

    /// List all folders
    pub async fn list(pool: &DatabasePool) -> Result<Vec<Folder>, sqlx::Error> {
        let folders = sqlx::query_as::<_, Folder>(
            "SELECT * FROM folders ORDER BY name"
        )
        .fetch_all(pool)
        .await?;

        Ok(folders)
    }

    /// Get folder tree (hierarchical structure)
    pub async fn get_tree(pool: &DatabasePool) -> Result<Vec<FolderWithChildren>, sqlx::Error> {
        // Get all folders
        let folders = Self::list(pool).await?;
        
        // Build hierarchical structure
        Ok(Self::build_folder_tree(folders))
    }

    /// Get folders by parent ID
    pub async fn get_by_parent(pool: &DatabasePool, parent_id: Option<&str>) -> Result<Vec<Folder>, sqlx::Error> {
        let folders = match parent_id {
            Some(parent) => {
                sqlx::query_as::<_, Folder>(
                    "SELECT * FROM folders WHERE parent_id = ? ORDER BY name"
                )
                .bind(parent)
                .fetch_all(pool)
                .await?
            }
            None => {
                sqlx::query_as::<_, Folder>(
                    "SELECT * FROM folders WHERE parent_id IS NULL ORDER BY name"
                )
                .fetch_all(pool)
                .await?
            }
        };

        Ok(folders)
    }

    /// Update folder
    pub async fn update(
        pool: &DatabasePool,
        id: &str,
        name: Option<String>,
        parent_id: Option<Option<String>>,
    ) -> Result<bool, sqlx::Error> {
        let mut query = QueryBuilder::new("UPDATE folders SET updated_at = CURRENT_TIMESTAMP");
        let mut has_updates = false;

        if let Some(name) = name {
            query.push(", name = ");
            query.push_bind(name);
            has_updates = true;
        }

        if let Some(parent_id) = parent_id {
            query.push(", parent_id = ");
            query.push_bind(parent_id);
            has_updates = true;
        }

        if !has_updates {
            return Ok(false);
        }

        query.push(" WHERE id = ");
        query.push_bind(id);

        let result = query.build().execute(pool).await?;
        Ok(result.rows_affected() > 0)
    }

    /// Delete folder (and optionally move entries to another folder)
    pub async fn delete(
        pool: &DatabasePool,
        id: &str,
        move_entries_to: Option<&str>,
    ) -> Result<bool, sqlx::Error> {
        // Move entries to new folder or root if specified
        if let Some(target_folder) = move_entries_to {
            sqlx::query("UPDATE entries SET folder_id = ? WHERE folder_id = ?")
                .bind(target_folder)
                .bind(id)
                .execute(pool)
                .await?;
        } else {
            sqlx::query("UPDATE entries SET folder_id = NULL WHERE folder_id = ?")
                .bind(id)
                .execute(pool)
                .await?;
        }

        // Delete the folder (this will cascade to child folders)
        let result = sqlx::query("DELETE FROM folders WHERE id = ?")
            .bind(id)
            .execute(pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Get entries in folder
    pub async fn get_entries(
        pool: &DatabasePool,
        folder_id: Option<&str>,
        limit: i32,
        offset: i32,
        include_archived: bool,
    ) -> Result<Vec<Entry>, sqlx::Error> {
        let mut query = QueryBuilder::new("SELECT * FROM entries WHERE is_deleted = FALSE");

        // Filter by folder
        match folder_id {
            Some(id) => {
                query.push(" AND folder_id = ");
                query.push_bind(id);
            }
            None => {
                query.push(" AND folder_id IS NULL");
            }
        }

        if !include_archived {
            query.push(" AND is_archived = FALSE");
        }

        query.push(" ORDER BY updated_at DESC LIMIT ");
        query.push_bind(limit);
        query.push(" OFFSET ");
        query.push_bind(offset);

        let entries = query
            .build_query_as::<Entry>()
            .fetch_all(pool)
            .await?;

        Ok(entries)
    }

    /// Move entry to folder
    pub async fn move_entry_to_folder(
        pool: &DatabasePool,
        entry_id: &str,
        folder_id: Option<&str>,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE entries SET folder_id = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        )
        .bind(folder_id)
        .bind(entry_id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Build hierarchical folder structure
    fn build_folder_tree(folders: Vec<Folder>) -> Vec<FolderWithChildren> {
        use std::collections::HashMap;

        // Create folder map without removing items during iteration
        let mut folder_map: HashMap<String, FolderWithChildren> = folders
            .into_iter()
            .map(|folder| {
                let id = folder.id.clone();
                (id, FolderWithChildren {
                    folder,
                    children: Vec::new(),
                })
            })
            .collect();

        // Detect circular references
        let mut visited = std::collections::HashSet::new();
        for folder_id in folder_map.keys() {
            if Self::has_circular_reference(&folder_map, folder_id, &mut visited) {
                eprintln!("Warning: Circular reference detected in folder tree starting from {}", folder_id);
                return Vec::new(); // Return empty tree to prevent recursion
            }
            visited.clear();
        }

        // Build parent-child relationships
        let folder_ids: Vec<String> = folder_map.keys().cloned().collect();
        
        for folder_id in folder_ids {
            let should_move = if let Some(folder) = folder_map.get(&folder_id) {
                if let Some(parent_id) = &folder.folder.parent_id {
                    folder_map.contains_key(parent_id)
                } else {
                    false
                }
            } else {
                false
            };

            if should_move {
                if let Some(folder_with_children) = folder_map.remove(&folder_id) {
                    if let Some(parent_id) = &folder_with_children.folder.parent_id {
                        if let Some(parent) = folder_map.get_mut(parent_id) {
                            parent.children.push(folder_with_children);
                        }
                    }
                }
            }
        }

        // Remaining folders in map are root folders
        let mut root_folders: Vec<FolderWithChildren> = folder_map.into_values().collect();
        
        // Sort root folders by name
        root_folders.sort_by(|a, b| a.folder.name.cmp(&b.folder.name));
        
        // Sort children recursively
        Self::sort_children_recursive(&mut root_folders);
        
        root_folders
    }

    fn has_circular_reference(
        folder_map: &HashMap<String, FolderWithChildren>,
        start_id: &str,
        visited: &mut std::collections::HashSet<String>
    ) -> bool {
        if visited.contains(start_id) {
            return true; // Circular reference found
        }
        
        if let Some(folder) = folder_map.get(start_id) {
            if let Some(parent_id) = &folder.folder.parent_id {
                visited.insert(start_id.to_string());
                let result = Self::has_circular_reference(folder_map, parent_id, visited);
                visited.remove(start_id);
                return result;
            }
        }
        
        false
    }

    fn sort_children_recursive(folders: &mut [FolderWithChildren]) {
        for folder in folders {
            folder.children.sort_by(|a, b| a.folder.name.cmp(&b.folder.name));
            Self::sort_children_recursive(&mut folder.children);
        }
    }
}

/// Folder with children for tree structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderWithChildren {
    pub folder: Folder,
    pub children: Vec<FolderWithChildren>,
}