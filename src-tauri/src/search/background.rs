use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::{RwLock, Mutex, mpsc, oneshot};
use tokio::time::{Duration, interval, timeout};
use chrono::{DateTime, Utc};
use serde::{Serialize, Deserialize};
use crate::database::DatabasePool;
use crate::search::SearchError;

/// Background indexing configuration
#[derive(Debug, Clone)]
pub struct BackgroundIndexingConfig {
    /// Maximum number of items in the indexing queue
    pub max_queue_size: usize,
    /// Number of worker threads for background processing
    pub worker_threads: usize,
    /// Batch size for bulk operations
    pub batch_size: usize,
    /// How often to process the queue (in seconds)
    pub processing_interval_seconds: u64,
    /// Timeout for individual indexing operations (in seconds)
    pub operation_timeout_seconds: u64,
    /// Maximum number of retries for failed operations
    pub max_retries: u32,
    /// Enable background cleanup of old index data
    pub enable_cleanup: bool,
    /// How often to run cleanup (in hours)
    pub cleanup_interval_hours: u64,
}

impl Default for BackgroundIndexingConfig {
    fn default() -> Self {
        Self {
            max_queue_size: 10000,
            worker_threads: 2,
            batch_size: 50,
            processing_interval_seconds: 5,
            operation_timeout_seconds: 30,
            max_retries: 3,
            enable_cleanup: true,
            cleanup_interval_hours: 24,
        }
    }
}

/// Background indexing task types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IndexingTask {
    /// Index a single entry
    IndexEntry {
        entry_id: String,
        content: String,
        metadata: IndexingMetadata,
    },
    /// Remove entry from all indexes
    RemoveEntry {
        entry_id: String,
    },
    /// Update existing entry in indexes
    UpdateEntry {
        entry_id: String,
        content: String,
        metadata: IndexingMetadata,
    },
    /// Rebuild entire index (maintenance operation)
    RebuildIndex {
        index_type: IndexType,
    },
    /// Optimize indexes (cleanup, defragmentation)
    OptimizeIndexes,
    /// Cleanup old or orphaned index data
    CleanupIndexes {
        older_than_days: u32,
    },
}

/// Type of index for rebuild operations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IndexType {
    FullText,
    Vector,
    All,
}

/// Metadata for indexing operations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexingMetadata {
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub tags: Vec<String>,
    pub word_count: Option<i32>,
    pub content_hash: Option<String>,
}

/// Status of a background indexing task
#[derive(Debug, Clone, Serialize)]
pub enum TaskStatus {
    Pending,
    Processing,
    Completed,
    Failed { error: String, retry_count: u32 },
    Cancelled,
}

/// Background indexing task with metadata
#[derive(Debug, Clone)]
pub struct QueuedTask {
    pub id: String,
    pub task: IndexingTask,
    pub status: TaskStatus,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub priority: TaskPriority,
    pub retry_count: u32,
}

/// Task priority for queue ordering
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

/// Background indexing statistics
#[derive(Debug, Clone, Serialize)]
pub struct BackgroundIndexingStats {
    pub queue_size: usize,
    pub tasks_processing: usize,
    pub total_tasks_processed: u64,
    pub total_tasks_failed: u64,
    pub average_processing_time_ms: f32,
    pub tasks_per_minute: f32,
    pub last_processed_at: Option<DateTime<Utc>>,
    pub worker_status: Vec<WorkerStatus>,
    pub memory_usage_mb: f32,
}

/// Individual worker status
#[derive(Debug, Clone, Serialize)]
pub struct WorkerStatus {
    pub worker_id: usize,
    pub status: String,
    pub current_task: Option<String>,
    pub tasks_processed: u64,
    pub last_activity: DateTime<Utc>,
}

/// Background indexing service
pub struct BackgroundIndexingService {
    config: BackgroundIndexingConfig,
    task_queue: Arc<RwLock<VecDeque<QueuedTask>>>,
    processing_stats: Arc<RwLock<ProcessingStats>>,
    task_sender: mpsc::UnboundedSender<QueuedTask>,
    shutdown_sender: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    pool: DatabasePool,
}

#[derive(Debug, Default)]
struct ProcessingStats {
    total_processed: u64,
    total_failed: u64,
    processing_times: Vec<u64>,
    last_processed: Option<DateTime<Utc>>,
}

impl BackgroundIndexingService {
    /// Create a new background indexing service
    pub async fn new(
        pool: DatabasePool,
        config: BackgroundIndexingConfig,
    ) -> Result<Self, SearchError> {
        let task_queue = Arc::new(RwLock::new(VecDeque::new()));
        let processing_stats = Arc::new(RwLock::new(ProcessingStats::default()));
        let (task_sender, task_receiver) = mpsc::unbounded_channel();
        let shutdown_sender = Arc::new(Mutex::new(None));
        
        let service = Self {
            config: config.clone(),
            task_queue: task_queue.clone(),
            processing_stats: processing_stats.clone(),
            task_sender,
            shutdown_sender: shutdown_sender.clone(),
            pool: pool.clone(),
        };
        
        // Start background workers
        service.start_workers(
            task_receiver,
            task_queue,
            processing_stats,
            pool,
            config,
            shutdown_sender,
        ).await;
        
        Ok(service)
    }
    
    /// Add a task to the indexing queue
    pub async fn queue_task(&self, task: IndexingTask, priority: TaskPriority) -> Result<String, SearchError> {
        let task_id = uuid::Uuid::new_v4().to_string();
        let queued_task = QueuedTask {
            id: task_id.clone(),
            task,
            status: TaskStatus::Pending,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
            priority,
            retry_count: 0,
        };
        
        // Check queue size limit
        {
            let queue = self.task_queue.read().await;
            if queue.len() >= self.config.max_queue_size {
                return Err(SearchError::InvalidParameters(
                    "Indexing queue is full".to_string()
                ));
            }
        }
        
        // Add to queue
        {
            let mut queue = self.task_queue.write().await;
            
            // Insert based on priority (higher priority first)
            let insert_index = queue.iter()
                .position(|existing| existing.priority < queued_task.priority)
                .unwrap_or(queue.len());
            
            queue.insert(insert_index, queued_task.clone());
        }
        
        // Notify workers
        if let Err(_) = self.task_sender.send(queued_task) {
            return Err(SearchError::VectorError(
                "Failed to notify background workers".to_string()
            ));
        }
        
        Ok(task_id)
    }
    
    /// Queue entry for indexing
    pub async fn queue_entry_indexing(
        &self,
        entry_id: String,
        content: String,
        metadata: IndexingMetadata,
        priority: TaskPriority,
    ) -> Result<String, SearchError> {
        let task = IndexingTask::IndexEntry {
            entry_id,
            content,
            metadata,
        };
        self.queue_task(task, priority).await
    }
    
    /// Queue entry removal
    pub async fn queue_entry_removal(
        &self,
        entry_id: String,
        priority: TaskPriority,
    ) -> Result<String, SearchError> {
        let task = IndexingTask::RemoveEntry { entry_id };
        self.queue_task(task, priority).await
    }
    
    /// Queue entry update
    pub async fn queue_entry_update(
        &self,
        entry_id: String,
        content: String,
        metadata: IndexingMetadata,
        priority: TaskPriority,
    ) -> Result<String, SearchError> {
        let task = IndexingTask::UpdateEntry {
            entry_id,
            content,
            metadata,
        };
        self.queue_task(task, priority).await
    }
    
    /// Queue index optimization
    pub async fn queue_optimization(&self) -> Result<String, SearchError> {
        let task = IndexingTask::OptimizeIndexes;
        self.queue_task(task, TaskPriority::Low).await
    }
    
    /// Queue index cleanup
    pub async fn queue_cleanup(&self, older_than_days: u32) -> Result<String, SearchError> {
        let task = IndexingTask::CleanupIndexes { older_than_days };
        self.queue_task(task, TaskPriority::Low).await
    }
    
    /// Get indexing statistics
    pub async fn get_stats(&self) -> BackgroundIndexingStats {
        let queue = self.task_queue.read().await;
        let stats = self.processing_stats.read().await;
        
        let queue_size = queue.len();
        let tasks_processing = queue.iter()
            .filter(|task| matches!(task.status, TaskStatus::Processing))
            .count();
        
        let average_processing_time_ms = if !stats.processing_times.is_empty() {
            stats.processing_times.iter().sum::<u64>() as f32 / stats.processing_times.len() as f32
        } else {
            0.0
        };
        
        let tasks_per_minute = if let Some(last_processed) = stats.last_processed {
            let minutes_elapsed = (Utc::now() - last_processed).num_minutes().max(1) as f32;
            stats.total_processed as f32 / minutes_elapsed
        } else {
            0.0
        };
        
        // Placeholder worker status
        let worker_status = (0..self.config.worker_threads)
            .map(|i| WorkerStatus {
                worker_id: i,
                status: "Running".to_string(),
                current_task: None,
                tasks_processed: stats.total_processed / self.config.worker_threads as u64,
                last_activity: Utc::now(),
            })
            .collect();
        
        BackgroundIndexingStats {
            queue_size,
            tasks_processing,
            total_tasks_processed: stats.total_processed,
            total_tasks_failed: stats.total_failed,
            average_processing_time_ms,
            tasks_per_minute,
            last_processed_at: stats.last_processed,
            worker_status,
            memory_usage_mb: 50.0, // Placeholder
        }
    }
    
    /// Get task status by ID
    pub async fn get_task_status(&self, task_id: &str) -> Option<TaskStatus> {
        let queue = self.task_queue.read().await;
        queue.iter()
            .find(|task| task.id == task_id)
            .map(|task| task.status.clone())
    }
    
    /// Get pending tasks count
    pub async fn get_pending_tasks_count(&self) -> usize {
        let queue = self.task_queue.read().await;
        queue.iter()
            .filter(|task| matches!(task.status, TaskStatus::Pending))
            .count()
    }
    
    /// Clear all pending tasks
    pub async fn clear_queue(&self) {
        let mut queue = self.task_queue.write().await;
        queue.retain(|task| matches!(task.status, TaskStatus::Processing));
    }
    
    /// Check if background indexing is healthy
    pub async fn is_healthy(&self) -> bool {
        let stats = self.get_stats().await;
        
        // Health checks
        let queue_not_overloaded = stats.queue_size < self.config.max_queue_size * 9 / 10;
        let reasonable_processing_time = stats.average_processing_time_ms < 10000.0; // 10 seconds
        let low_failure_rate = if stats.total_tasks_processed > 0 {
            (stats.total_tasks_failed as f32 / stats.total_tasks_processed as f32) < 0.1
        } else {
            true
        };
        
        queue_not_overloaded && reasonable_processing_time && low_failure_rate
    }
    
    /// Shutdown the background indexing service
    pub async fn shutdown(&self) {
        let mut shutdown_sender = self.shutdown_sender.lock().await;
        if let Some(sender) = shutdown_sender.take() {
            let _ = sender.send(());
        }
    }
    
    /// Start background worker threads
    async fn start_workers(
        &self,
        mut task_receiver: mpsc::UnboundedReceiver<QueuedTask>,
        task_queue: Arc<RwLock<VecDeque<QueuedTask>>>,
        processing_stats: Arc<RwLock<ProcessingStats>>,
        pool: DatabasePool,
        config: BackgroundIndexingConfig,
        shutdown_sender: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    ) {
        let (shutdown_tx, mut shutdown_rx) = oneshot::channel();
        *shutdown_sender.lock().await = Some(shutdown_tx);
        
        // Spawn processing interval timer
        let queue_clone = task_queue.clone();
        let stats_clone = processing_stats.clone();
        let pool_clone = pool.clone();
        let config_clone = config.clone();
        
        tokio::spawn(async move {
            let mut interval_timer = interval(Duration::from_secs(config_clone.processing_interval_seconds));
            
            loop {
                tokio::select! {
                    _ = interval_timer.tick() => {
                        Self::process_queue_batch(
                            &queue_clone,
                            &stats_clone,
                            &pool_clone,
                            &config_clone,
                        ).await;
                    }
                    _ = &mut shutdown_rx => {
                        break;
                    }
                }
            }
        });
        
        // Spawn cleanup timer if enabled
        if config.enable_cleanup {
            let pool_clone = pool.clone();
            let config_clone = config.clone();
            
            tokio::spawn(async move {
                let mut cleanup_timer = interval(Duration::from_secs(config_clone.cleanup_interval_hours * 3600));
                
                loop {
                    cleanup_timer.tick().await;
                    Self::run_cleanup(&pool_clone).await;
                }
            });
        }
    }
    
    /// Process a batch of queued tasks
    async fn process_queue_batch(
        task_queue: &Arc<RwLock<VecDeque<QueuedTask>>>,
        processing_stats: &Arc<RwLock<ProcessingStats>>,
        pool: &DatabasePool,
        config: &BackgroundIndexingConfig,
    ) {
        let tasks_to_process = {
            let mut queue = task_queue.write().await;
            let mut batch = Vec::new();
            
            for _ in 0..config.batch_size {
                if let Some(mut task) = queue.pop_front() {
                    if matches!(task.status, TaskStatus::Pending) {
                        task.status = TaskStatus::Processing;
                        task.started_at = Some(Utc::now());
                        batch.push(task);
                    }
                } else {
                    break;
                }
            }
            
            batch
        };
        
        if tasks_to_process.is_empty() {
            return;
        }
        
        // Process tasks concurrently
        let futures = tasks_to_process.into_iter().map(|task| {
            Self::process_single_task(task, pool.clone(), config.clone())
        });
        
        let results = futures::future::join_all(futures).await;
        
        // Update statistics
        let mut stats = processing_stats.write().await;
        for (success, processing_time_ms) in results {
            if success {
                stats.total_processed += 1;
            } else {
                stats.total_failed += 1;
            }
            
            stats.processing_times.push(processing_time_ms);
            if stats.processing_times.len() > 1000 {
                stats.processing_times.remove(0);
            }
        }
        stats.last_processed = Some(Utc::now());
    }
    
    /// Process a single indexing task
    async fn process_single_task(
        mut task: QueuedTask,
        pool: DatabasePool,
        config: BackgroundIndexingConfig,
    ) -> (bool, u64) {
        let start_time = std::time::Instant::now();
        
        let result = timeout(
            Duration::from_secs(config.operation_timeout_seconds),
            Self::execute_task(&task.task, &pool),
        ).await;
        
        let processing_time_ms = start_time.elapsed().as_millis() as u64;
        
        match result {
            Ok(Ok(())) => {
                task.status = TaskStatus::Completed;
                task.completed_at = Some(Utc::now());
                (true, processing_time_ms)
            }
            Ok(Err(error)) => {
                task.retry_count += 1;
                
                if task.retry_count <= config.max_retries {
                    task.status = TaskStatus::Pending; // Retry
                } else {
                    task.status = TaskStatus::Failed {
                        error: error.to_string(),
                        retry_count: task.retry_count,
                    };
                }
                
                (false, processing_time_ms)
            }
            Err(_) => {
                task.retry_count += 1;
                
                if task.retry_count <= config.max_retries {
                    task.status = TaskStatus::Pending; // Retry
                } else {
                    task.status = TaskStatus::Failed {
                        error: "Operation timed out".to_string(),
                        retry_count: task.retry_count,
                    };
                }
                
                (false, processing_time_ms)
            }
        }
    }
    
    /// Execute a specific indexing task
    async fn execute_task(task: &IndexingTask, pool: &DatabasePool) -> Result<(), SearchError> {
        match task {
            IndexingTask::IndexEntry { entry_id, content: _, metadata: _ } => {
                // Placeholder implementation - would integrate with actual FTS and vector indexing
                log::info!("Indexing entry: {}", entry_id);
                tokio::time::sleep(Duration::from_millis(100)).await; // Simulate work
                Ok(())
            }
            IndexingTask::RemoveEntry { entry_id } => {
                log::info!("Removing entry from indexes: {}", entry_id);
                tokio::time::sleep(Duration::from_millis(50)).await; // Simulate work
                Ok(())
            }
            IndexingTask::UpdateEntry { entry_id, content: _, metadata: _ } => {
                log::info!("Updating entry in indexes: {}", entry_id);
                tokio::time::sleep(Duration::from_millis(150)).await; // Simulate work
                Ok(())
            }
            IndexingTask::RebuildIndex { index_type } => {
                log::info!("Rebuilding index: {:?}", index_type);
                tokio::time::sleep(Duration::from_secs(5)).await; // Simulate work
                Ok(())
            }
            IndexingTask::OptimizeIndexes => {
                log::info!("Optimizing indexes");
                tokio::time::sleep(Duration::from_secs(2)).await; // Simulate work
                Ok(())
            }
            IndexingTask::CleanupIndexes { older_than_days } => {
                log::info!("Cleaning up indexes older than {} days", older_than_days);
                tokio::time::sleep(Duration::from_secs(1)).await; // Simulate work
                Ok(())
            }
        }
    }
    
    /// Run periodic cleanup operations
    async fn run_cleanup(pool: &DatabasePool) {
        log::info!("Running background index cleanup");
        // Placeholder implementation - would clean up orphaned index entries, etc.
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

impl Drop for BackgroundIndexingService {
    fn drop(&mut self) {
        // Attempt graceful shutdown
        let shutdown_sender = self.shutdown_sender.clone();
        tokio::spawn(async move {
            let mut sender = shutdown_sender.lock().await;
            if let Some(tx) = sender.take() {
                let _ = tx.send(());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::initialize_database;
    
    #[ignore] // Temporarily disabled due to missing tempfile dependency
    #[tokio::test]
    async fn test_background_indexing_service() {
        // Create test database
        let temp_dir = std::env::temp_dir(); // Use standard library instead
        let db_path = temp_dir.join("test_privacy.db");
        let pool = initialize_database(&db_path).await.unwrap();
        
        let config = BackgroundIndexingConfig {
            max_queue_size: 100,
            worker_threads: 1,
            batch_size: 5,
            processing_interval_seconds: 1,
            operation_timeout_seconds: 10,
            max_retries: 2,
            enable_cleanup: false,
            cleanup_interval_hours: 1,
        };
        
        let service = BackgroundIndexingService::new(pool, config).await.unwrap();
        
        // Queue some tasks
        let metadata = IndexingMetadata {
            title: "Test Entry".to_string(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            tags: vec!["test".to_string()],
            word_count: Some(100),
            content_hash: Some("abc123".to_string()),
        };
        
        let task_id = service.queue_entry_indexing(
            "entry-1".to_string(),
            "Test content".to_string(),
            metadata,
            TaskPriority::Normal,
        ).await.unwrap();
        
        // Check initial stats
        let stats = service.get_stats().await;
        assert_eq!(stats.queue_size, 1);
        assert_eq!(stats.tasks_processing, 0);
        
        // Wait for processing
        tokio::time::sleep(Duration::from_secs(2)).await;
        
        // Check that task was processed
        let final_stats = service.get_stats().await;
        assert_eq!(final_stats.total_tasks_processed, 1);
        assert!(service.is_healthy().await);
        
        service.shutdown().await;
    }
}