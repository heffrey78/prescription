//! Privacy-related Tauri command handlers

use crate::privacy::{
    get_privacy_manager, PrivacyConfig, PrivacyStats, PrivacyReport, 
    DataSourceAudit, AuditEntry, ExternalConnectionRequest,
    record_local_operation, DataOperation
};

/// Get privacy enforcement statistics
#[tauri::command]
pub async fn get_privacy_stats() -> Result<PrivacyStats, String> {
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    Ok(manager.get_stats().await)
}

/// Get privacy configuration
#[tauri::command]
pub async fn get_privacy_config() -> Result<PrivacyConfig, String> {
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    Ok(manager.get_config().await)
}

/// Update privacy configuration
#[tauri::command]
pub async fn update_privacy_config(config: PrivacyConfig) -> Result<(), String> {
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    manager.update_config(config).await
        .map_err(|e| e.to_string())
}

/// Generate comprehensive privacy compliance report
#[tauri::command]
pub async fn generate_privacy_report() -> Result<PrivacyReport, String> {
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    Ok(manager.generate_privacy_report().await)
}

/// Get audit log entries
#[tauri::command]
pub async fn get_audit_log(limit: Option<usize>) -> Result<Vec<AuditEntry>, String> {
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    Ok(manager.get_audit_log(limit).await)
}

/// Get external connection requests (should be empty if privacy is enforced)
#[tauri::command]
pub async fn get_external_requests() -> Result<Vec<ExternalConnectionRequest>, String> {
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    Ok(manager.get_external_requests().await)
}

/// Verify all data sources are local
#[tauri::command]
pub async fn verify_local_data_sources() -> Result<Vec<DataSourceAudit>, String> {
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    Ok(manager.verify_local_data_sources().await)
}

/// Cleanup old audit entries
#[tauri::command]
pub async fn cleanup_audit_log() -> Result<usize, String> {
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    manager.cleanup_audit_log().await
        .map_err(|e| e.to_string())
}

/// Test privacy enforcement by attempting to record different operations
#[tauri::command]
pub async fn test_privacy_enforcement() -> Result<String, String> {
    // Test various local operations
    let operations = vec![
        (DataOperation::EntryRead, "Test entry read"),
        (DataOperation::EntryWrite, "Test entry write"),
        (DataOperation::EmbeddingGeneration, "Test embedding generation"),
        (DataOperation::AIProcessing, "Test AI processing"),
        (DataOperation::Search, "Test search operation"),
        (DataOperation::DatabaseAccess, "Test database access"),
        (DataOperation::FileSystemAccess, "Test file access"),
    ];

    let mut results = Vec::new();
    
    for (operation, description) in operations {
        match record_local_operation(
            operation.clone(),
            description.to_string(),
            Some(1024), // Mock data size
            Some(10),   // Mock duration
        ).await {
            Ok(_) => results.push(format!("{:?}: OK", operation)),
            Err(e) => results.push(format!("{:?}: ERROR - {}", operation, e)),
        }
    }

    // Test external connection (should be blocked)
    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    
    match manager.request_external_connection(
        "https://api.example.com".to_string(),
        "Test external API call".to_string(),
        Some("Test data".to_string()),
        true,
    ).await {
        Ok(_) => results.push("External connection: ALLOWED (ERROR - should be blocked)".to_string()),
        Err(_) => results.push("External connection: BLOCKED (OK)".to_string()),
    }

    Ok(results.join("\n"))
}

/// Record manual privacy operation for testing
#[tauri::command]
pub async fn record_privacy_operation(
    operation_type: String,
    description: String,
    is_local: bool,
    data_size_bytes: Option<u64>,
) -> Result<(), String> {
    let operation = match operation_type.as_str() {
        "entry_read" => DataOperation::EntryRead,
        "entry_write" => DataOperation::EntryWrite,
        "embedding_generation" => DataOperation::EmbeddingGeneration,
        "ai_processing" => DataOperation::AIProcessing,
        "search" => DataOperation::Search,
        "database_access" => DataOperation::DatabaseAccess,
        "file_system_access" => DataOperation::FileSystemAccess,
        "external_connection" => DataOperation::ExternalConnection,
        _ => return Err("Invalid operation type".to_string()),
    };

    let manager = get_privacy_manager().await
        .map_err(|e| e.to_string())?;
    
    manager.record_operation(
        operation,
        description,
        is_local,
        None, // external_endpoint
        data_size_bytes,
        Some(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64 % 1000), // Mock duration
    ).await.map_err(|e| e.to_string())
}