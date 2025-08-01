//! Database integrity checking and auto-repair functionality
//! 
//! Provides PRAGMA integrity checks, corruption detection, and automatic
//! repair mechanisms to ensure database reliability.

use super::DatabasePool;
use sqlx::{Row, Transaction};
use std::path::Path;
use tokio::fs;

/// Database integrity checker and repair service
pub struct IntegrityChecker {
    pool: DatabasePool,
}

/// Result of integrity check
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct IntegrityCheckResult {
    pub has_corruption: bool,
    pub corrupted_tables: Vec<String>,
    pub quick_check_passed: bool,
    pub integrity_check_passed: bool,
    pub foreign_key_violations: Vec<ForeignKeyViolation>,
    pub repair_actions_taken: Vec<String>,
    pub backup_created: Option<String>,
}

/// Foreign key violation details
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ForeignKeyViolation {
    pub table: String,
    pub rowid: i64,
    pub parent_table: String,
    pub fkid: i64,
}

/// Repair strategy for different corruption types
#[derive(Debug, Clone)]
pub enum RepairStrategy {
    /// Drop and recreate corrupted indexes
    RecreateIndexes,
    /// Rebuild corrupted tables from backup
    RestoreFromBackup,
    /// Export good data and recreate database
    FullReconstruction,
    /// Vacuum and reindex
    VacuumReindex,
}

impl IntegrityChecker {
    /// Create new integrity checker
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }

    /// Perform comprehensive integrity check on startup
    pub async fn startup_check(&self) -> Result<IntegrityCheckResult, sqlx::Error> {
        log::info!("Starting database integrity check...");
        
        let mut result = IntegrityCheckResult {
            has_corruption: false,
            corrupted_tables: Vec::new(),
            quick_check_passed: false,
            integrity_check_passed: false,
            foreign_key_violations: Vec::new(),
            repair_actions_taken: Vec::new(),
            backup_created: None,
        };

        // Step 1: Quick integrity check
        result.quick_check_passed = self.quick_check().await?;
        if !result.quick_check_passed {
            log::warn!("Quick integrity check failed");
            result.has_corruption = true;
        }

        // Step 2: Full integrity check if quick check passed
        if result.quick_check_passed {
            result.integrity_check_passed = self.full_integrity_check().await?;
            if !result.integrity_check_passed {
                log::warn!("Full integrity check failed");
                result.has_corruption = true;
            }
        }

        // Step 3: Foreign key constraint check
        result.foreign_key_violations = self.check_foreign_keys().await?;
        if !result.foreign_key_violations.is_empty() {
            log::warn!("Found {} foreign key violations", result.foreign_key_violations.len());
            result.has_corruption = true;
        }

        // Step 4: Check for corrupted tables
        result.corrupted_tables = self.identify_corrupted_tables().await?;
        if !result.corrupted_tables.is_empty() {
            log::warn!("Found {} corrupted tables: {:?}", result.corrupted_tables.len(), result.corrupted_tables);
            result.has_corruption = true;
        }

        // Step 5: Attempt auto-repair if corruption detected
        if result.has_corruption {
            log::info!("Corruption detected, attempting auto-repair...");
            
            // Create backup before repair
            if let Ok(backup_path) = self.create_backup().await {
                result.backup_created = Some(backup_path);
                log::info!("Backup created before repair");
            }

            // Attempt repair
            result.repair_actions_taken = self.auto_repair(&result).await?;
            
            // Re-check after repair
            let post_repair_quick = self.quick_check().await?;
            let post_repair_full = if post_repair_quick {
                self.full_integrity_check().await?
            } else {
                false
            };

            if post_repair_quick && post_repair_full {
                log::info!("Auto-repair successful");
                result.has_corruption = false;
                result.quick_check_passed = true;
                result.integrity_check_passed = true;
            } else {
                log::error!("Auto-repair failed, manual intervention required");
            }
        } else {
            log::info!("Database integrity check passed");
        }

        Ok(result)
    }

    /// Quick integrity check using PRAGMA quick_check
    async fn quick_check(&self) -> Result<bool, sqlx::Error> {
        let result: String = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&self.pool)
            .await?;

        Ok(result == "ok")
    }

    /// Full integrity check using PRAGMA integrity_check
    async fn full_integrity_check(&self) -> Result<bool, sqlx::Error> {
        let result: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&self.pool)
            .await?;

        Ok(result == "ok")
    }

    /// Check foreign key constraints
    async fn check_foreign_keys(&self) -> Result<Vec<ForeignKeyViolation>, sqlx::Error> {
        // Enable foreign key checking temporarily
        sqlx::query("PRAGMA foreign_key_check")
            .execute(&self.pool)
            .await?;

        let rows = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&self.pool)
            .await?;

        let mut violations = Vec::new();
        for row in rows {
            violations.push(ForeignKeyViolation {
                table: row.get(0),
                rowid: row.get(1),
                parent_table: row.get(2),
                fkid: row.get(3),
            });
        }

        Ok(violations)
    }

    /// Identify tables with corruption
    async fn identify_corrupted_tables(&self) -> Result<Vec<String>, sqlx::Error> {
        let mut corrupted_tables = Vec::new();

        // Get list of all tables
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"
        )
        .fetch_all(&self.pool)
        .await?;

        // Check each table individually
        for table in tables {
            let check_sql = format!("PRAGMA integrity_check({})", table);
            match sqlx::query_scalar::<_, String>(&check_sql)
                .fetch_one(&self.pool)
                .await
            {
                Ok(result) if result != "ok" => {
                    corrupted_tables.push(table);
                }
                Err(_) => {
                    corrupted_tables.push(table);
                }
                _ => {}
            }
        }

        Ok(corrupted_tables)
    }

    /// Create database backup
    async fn create_backup(&self) -> Result<String, Box<dyn std::error::Error>> {
        let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let backup_filename = format!("prescription_backup_{}.db", timestamp);
        let backup_path = std::path::Path::new("./backups").join(&backup_filename);

        // Ensure backup directory exists
        if let Some(parent) = backup_path.parent() {
            fs::create_dir_all(parent).await?;
        }

        // Use SQLite backup API through VACUUM INTO
        let backup_sql = format!("VACUUM INTO '{}'", backup_path.display());
        sqlx::query(&backup_sql)
            .execute(&self.pool)
            .await?;

        Ok(backup_path.to_string_lossy().to_string())
    }

    /// Attempt automatic repair
    async fn auto_repair(&self, integrity_result: &IntegrityCheckResult) -> Result<Vec<String>, sqlx::Error> {
        let mut repair_actions = Vec::new();

        // Determine repair strategy
        let strategy = self.determine_repair_strategy(integrity_result);
        
        match strategy {
            RepairStrategy::VacuumReindex => {
                repair_actions.extend(self.vacuum_and_reindex().await?);
            }
            RepairStrategy::RecreateIndexes => {
                repair_actions.extend(self.recreate_indexes().await?);
            }
            RepairStrategy::RestoreFromBackup => {
                if let Some(backup_path) = &integrity_result.backup_created {
                    repair_actions.extend(self.restore_from_backup(backup_path).await?);
                }
            }
            RepairStrategy::FullReconstruction => {
                repair_actions.push("Full reconstruction recommended - manual intervention required".to_string());
            }
        }

        // Fix foreign key violations
        if !integrity_result.foreign_key_violations.is_empty() {
            repair_actions.extend(self.fix_foreign_key_violations(&integrity_result.foreign_key_violations).await?);
        }

        Ok(repair_actions)
    }

    /// Determine appropriate repair strategy
    fn determine_repair_strategy(&self, result: &IntegrityCheckResult) -> RepairStrategy {
        if !result.corrupted_tables.is_empty() {
            if result.corrupted_tables.len() > 2 {
                RepairStrategy::FullReconstruction
            } else {
                RepairStrategy::RestoreFromBackup
            }
        } else if !result.foreign_key_violations.is_empty() {
            RepairStrategy::VacuumReindex
        } else if !result.quick_check_passed || !result.integrity_check_passed {
            RepairStrategy::RecreateIndexes
        } else {
            RepairStrategy::VacuumReindex
        }
    }

    /// Vacuum database and recreate indexes
    async fn vacuum_and_reindex(&self) -> Result<Vec<String>, sqlx::Error> {
        let mut actions = Vec::new();

        // VACUUM to rebuild database file
        sqlx::query("VACUUM").execute(&self.pool).await?;
        actions.push("Executed VACUUM to rebuild database".to_string());

        // REINDEX to rebuild all indexes
        sqlx::query("REINDEX").execute(&self.pool).await?;
        actions.push("Executed REINDEX to rebuild indexes".to_string());

        // Update statistics
        sqlx::query("ANALYZE").execute(&self.pool).await?;
        actions.push("Updated database statistics".to_string());

        Ok(actions)
    }

    /// Recreate all indexes
    async fn recreate_indexes(&self) -> Result<Vec<String>, sqlx::Error> {
        let mut actions = Vec::new();

        // Get all index creation SQL
        let indexes: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, sql FROM sqlite_master WHERE type='index' AND name NOT LIKE 'sqlite_%' AND sql IS NOT NULL"
        )
        .fetch_all(&self.pool)
        .await?;

        // Drop and recreate each index
        for (index_name, create_sql) in indexes {
            // Drop index
            let drop_sql = format!("DROP INDEX IF EXISTS {}", index_name);
            sqlx::query(&drop_sql).execute(&self.pool).await?;
            
            // Recreate index
            sqlx::query(&create_sql).execute(&self.pool).await?;
            
            actions.push(format!("Recreated index: {}", index_name));
        }

        Ok(actions)
    }

    /// Restore from backup (placeholder - would need proper implementation)
    async fn restore_from_backup(&self, _backup_path: &str) -> Result<Vec<String>, sqlx::Error> {
        // This is a placeholder - actual implementation would be complex
        // and require careful handling of the current database connection
        Ok(vec!["Backup restore not implemented - manual intervention required".to_string()])
    }

    /// Fix foreign key violations
    async fn fix_foreign_key_violations(&self, violations: &[ForeignKeyViolation]) -> Result<Vec<String>, sqlx::Error> {
        let mut actions = Vec::new();

        for violation in violations {
            // For now, just log the violation - actual fixing would require
            // business logic to determine the correct action
            let action = format!(
                "Foreign key violation in table {} (rowid: {}) referencing {} - requires manual review",
                violation.table, violation.rowid, violation.parent_table
            );
            actions.push(action);
            
            log::warn!("Foreign key violation: {} rowid {} -> {} fkid {}", 
                violation.table, violation.rowid, violation.parent_table, violation.fkid);
        }

        Ok(actions)
    }

    /// Check if database file is writable and accessible
    pub async fn check_file_accessibility(&self, db_path: &Path) -> Result<bool, Box<dyn std::error::Error>> {
        // Check if file exists and is readable
        if !db_path.exists() {
            return Ok(false);
        }

        // Try to read the file
        let metadata = fs::metadata(db_path).await?;
        if metadata.len() == 0 {
            return Ok(false);
        }

        // Check if we can write to the file
        let file = fs::OpenOptions::new()
            .write(true)
            .append(true)
            .open(db_path)
            .await;

        Ok(file.is_ok())
    }

    /// Scheduled integrity check (lighter version for periodic checks)
    pub async fn periodic_check(&self) -> Result<bool, sqlx::Error> {
        // Just do a quick check for periodic monitoring
        self.quick_check().await
    }
}

/// Initialize integrity checking on database startup
pub async fn initialize_integrity_checking(pool: &DatabasePool) -> Result<IntegrityCheckResult, sqlx::Error> {
    let checker = IntegrityChecker::new(pool.clone());
    checker.startup_check().await
}

/// Perform periodic integrity check
pub async fn periodic_integrity_check(pool: &DatabasePool) -> Result<bool, sqlx::Error> {
    let checker = IntegrityChecker::new(pool.clone());
    checker.periodic_check().await
}