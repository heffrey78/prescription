//! Automatic save functionality with transaction safety
//! 
//! Provides debounced auto-save capabilities and transaction rollback
//! to ensure data integrity without performance penalties.

use super::DatabasePool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};
use tokio::time::{Duration, Instant, sleep};
use sqlx::Transaction;

/// Auto-save manager that handles debounced saves with transaction safety
pub struct AutoSaveManager {
    pool: Arc<DatabasePool>,
    pending_saves: Arc<RwLock<HashMap<String, PendingSave>>>,
    save_handles: Arc<Mutex<HashMap<String, tokio::task::JoinHandle<()>>>>,
    debounce_duration: Duration,
}

/// Represents a pending save operation
#[derive(Clone)]
struct PendingSave {
    entry_id: String,
    title: Option<String>,
    content: Option<String>,
    content_hash: Option<String>,
    word_count: Option<i32>,
    character_count: Option<i32>,
    timestamp: Instant,
}

impl AutoSaveManager {
    /// Create new AutoSaveManager with specified debounce duration
    pub fn new(pool: Arc<DatabasePool>, debounce_ms: u64) -> Self {
        Self {
            pool,
            pending_saves: Arc::new(RwLock::new(HashMap::new())),
            save_handles: Arc::new(Mutex::new(HashMap::new())),
            debounce_duration: Duration::from_millis(debounce_ms),
        }
    }

    /// Schedule an auto-save for an entry (debounced)
    pub async fn schedule_save(
        &self,
        entry_id: String,
        title: Option<String>,
        content: Option<String>,
        content_hash: Option<String>,
        word_count: Option<i32>,
        character_count: Option<i32>,
    ) -> Result<(), sqlx::Error> {
        let pending_save = PendingSave {
            entry_id: entry_id.clone(),
            title,
            content,
            content_hash,
            word_count,
            character_count,
            timestamp: Instant::now(),
        };

        // Update pending saves
        {
            let mut pending = self.pending_saves.write().await;
            pending.insert(entry_id.clone(), pending_save);
        }

        // Cancel existing save task if any
        {
            let mut handles = self.save_handles.lock().await;
            if let Some(handle) = handles.remove(&entry_id) {
                handle.abort();
            }
        }

        // Start new debounced save task
        let pool = Arc::clone(&self.pool);
        let pending_saves = Arc::clone(&self.pending_saves);
        let save_handles = Arc::clone(&self.save_handles);
        let debounce_duration = self.debounce_duration;
        let entry_id_clone = entry_id.clone();

        let handle = tokio::spawn(async move {
            sleep(debounce_duration).await;

            // Get the pending save
            let save_data = {
                let mut pending = pending_saves.write().await;
                pending.remove(&entry_id_clone)
            };

            if let Some(save_data) = save_data {
                // Perform the actual save with transaction safety
                if let Err(e) = Self::execute_save(&pool, save_data).await {
                    log::error!("Auto-save failed for entry {}: {}", entry_id_clone, e);
                }
            }

            // Remove handle from active handles
            {
                let mut handles = save_handles.lock().await;
                handles.remove(&entry_id_clone);
            }
        });

        // Store the handle
        {
            let mut handles = self.save_handles.lock().await;
            handles.insert(entry_id, handle);
        }

        Ok(())
    }

    /// Execute the actual save with transaction safety
    async fn execute_save(pool: &DatabasePool, save_data: PendingSave) -> Result<(), sqlx::Error> {
        let mut tx = pool.begin().await?;

        match Self::save_with_transaction(&mut tx, &save_data).await {
            Ok(_) => {
                tx.commit().await?;
                log::debug!("Auto-save completed for entry: {}", save_data.entry_id);
                Ok(())
            }
            Err(e) => {
                if let Err(rollback_err) = tx.rollback().await {
                    log::error!("Failed to rollback transaction: {}", rollback_err);
                }
                log::error!("Auto-save transaction failed for entry {}: {}", save_data.entry_id, e);
                Err(e)
            }
        }
    }

    /// Save entry within a transaction
    async fn save_with_transaction(
        tx: &mut Transaction<'_, sqlx::Sqlite>,
        save_data: &PendingSave,
    ) -> Result<(), sqlx::Error> {
        // Check if entry exists
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM entries WHERE id = ? AND is_deleted = FALSE)"
        )
        .bind(&save_data.entry_id)
        .fetch_one(&mut **tx)
        .await?;

        if exists {
            // Update existing entry
            let mut query_parts = vec!["UPDATE entries SET updated_at = CURRENT_TIMESTAMP"];
            let mut bind_values: Vec<Box<dyn sqlx::Encode<'_, sqlx::Sqlite> + Send + Sync>> = vec![];

            if let Some(ref title) = save_data.title {
                query_parts.push(", title = ?");
                bind_values.push(Box::new(title.clone()));
            }

            if let Some(ref content_hash) = save_data.content_hash {
                query_parts.push(", content_hash = ?");
                bind_values.push(Box::new(content_hash.clone()));
            }

            if let Some(word_count) = save_data.word_count {
                query_parts.push(", word_count = ?");
                bind_values.push(Box::new(word_count));
            }

            if let Some(character_count) = save_data.character_count {
                query_parts.push(", character_count = ?");
                bind_values.push(Box::new(character_count));
            }

            query_parts.push(" WHERE id = ?");
            bind_values.push(Box::new(save_data.entry_id.clone()));

            let query_str = query_parts.join("");
            let mut query = sqlx::query::<sqlx::Sqlite>(&query_str);

            // Bind all values - simplified approach removed due to complexity
            // Using the more straightforward approach below instead

            // Simpler approach with individual field updates
            if save_data.title.is_some() || save_data.content_hash.is_some() || 
               save_data.word_count.is_some() || save_data.character_count.is_some() {
                sqlx::query(
                    r#"
                    UPDATE entries 
                    SET title = COALESCE(?, title),
                        content_hash = COALESCE(?, content_hash),
                        word_count = COALESCE(?, word_count),
                        character_count = COALESCE(?, character_count),
                        updated_at = CURRENT_TIMESTAMP
                    WHERE id = ?
                    "#
                )
                .bind(&save_data.title)
                .bind(&save_data.content_hash)
                .bind(&save_data.word_count)
                .bind(&save_data.character_count)
                .bind(&save_data.entry_id)
                .execute(&mut **tx)
                .await?;
            }
        } else {
            // Create new entry if it doesn't exist
            log::warn!("Entry {} not found during auto-save, skipping", save_data.entry_id);
        }

        Ok(())
    }

    /// Force save all pending entries immediately
    pub async fn flush_all(&self) -> Result<Vec<String>, sqlx::Error> {
        let pending_saves = {
            let mut pending = self.pending_saves.write().await;
            std::mem::take(&mut *pending)
        };

        // Cancel all pending tasks
        {
            let mut handles = self.save_handles.lock().await;
            for (_, handle) in handles.drain() {
                handle.abort();
            }
        }

        let mut saved_entries = Vec::new();
        for (entry_id, save_data) in pending_saves {
            match Self::execute_save(&self.pool, save_data).await {
                Ok(_) => saved_entries.push(entry_id.clone()),
                Err(e) => {
                    log::error!("Failed to flush save for entry {}: {}", entry_id, e);
                    return Err(e);
                }
            }
        }

        Ok(saved_entries)
    }

    /// Get count of pending saves
    pub async fn pending_count(&self) -> usize {
        let pending = self.pending_saves.read().await;
        pending.len()
    }

    /// Check if there are any pending saves for a specific entry
    pub async fn has_pending_save(&self, entry_id: &str) -> bool {
        let pending = self.pending_saves.read().await;
        pending.contains_key(entry_id)
    }
}

/// Global auto-save manager instance
static AUTO_SAVE_MANAGER: tokio::sync::OnceCell<AutoSaveManager> = tokio::sync::OnceCell::const_new();

/// Initialize the global auto-save manager
pub async fn initialize_autosave(pool: Arc<DatabasePool>) -> Result<(), sqlx::Error> {
    let manager = AutoSaveManager::new(pool, 2000); // 2 second debounce
    AUTO_SAVE_MANAGER.set(manager).map_err(|_| {
        sqlx::Error::Configuration("Auto-save manager already initialized".into())
    })?;
    Ok(())
}

/// Get the global auto-save manager
pub fn get_autosave_manager() -> Option<&'static AutoSaveManager> {
    AUTO_SAVE_MANAGER.get()
}

/// Schedule an auto-save using the global manager
pub async fn schedule_autosave(
    entry_id: String,
    title: Option<String>,
    content: Option<String>,
    content_hash: Option<String>,
    word_count: Option<i32>,
    character_count: Option<i32>,
) -> Result<(), sqlx::Error> {
    if let Some(manager) = get_autosave_manager() {
        manager.schedule_save(entry_id, title, content, content_hash, word_count, character_count).await
    } else {
        Err(sqlx::Error::Configuration("Auto-save manager not initialized".into()))
    }
}

/// Flush all pending saves using the global manager
pub async fn flush_all_saves() -> Result<Vec<String>, sqlx::Error> {
    if let Some(manager) = get_autosave_manager() {
        manager.flush_all().await
    } else {
        Ok(vec![])
    }
}