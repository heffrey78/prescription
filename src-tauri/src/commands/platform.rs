use crate::platform::PlatformConfig;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_platform_info(
    platform_config: State<'_, Arc<PlatformConfig>>,
) -> Result<PlatformConfig, String> {
    Ok(platform_config.as_ref().clone())
}

#[tauri::command]
pub async fn validate_file_path(
    platform_config: State<'_, Arc<PlatformConfig>>,
    path: String,
) -> Result<bool, String> {
    Ok(platform_config.is_valid_path(&path))
}

#[tauri::command]
pub async fn normalize_file_path(
    _platform_config: State<'_, Arc<PlatformConfig>>,
    path: String,
) -> Result<String, String> {
    Ok(PlatformConfig::normalize_path(&path))
}

#[tauri::command]
pub async fn get_platform_directories(
    platform_config: State<'_, Arc<PlatformConfig>>,
) -> Result<serde_json::Value, String> {
    let dirs = serde_json::json!({
        "data_dir": platform_config.data_dir,
        "config_dir": platform_config.config_dir,
        "cache_dir": platform_config.cache_dir,
        "log_dir": platform_config.log_dir,
        "database_path": platform_config.database_path(),
        "config_file_path": platform_config.config_file_path(),
        "log_file_path": platform_config.log_file_path(),
        "embeddings_cache_dir": platform_config.embeddings_cache_dir(),
        "temp_dir": platform_config.temp_dir()
    });
    
    Ok(dirs)
}