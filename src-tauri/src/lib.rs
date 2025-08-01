mod database;
mod commands;
mod ai;
mod search;
mod vector;
mod platform;
mod privacy;

use database::initialize_database;
use commands::*;
use ai::AIService;
use search::SearchService;
use platform::PlatformConfig;
use privacy::{initialize_privacy_manager, PrivacyConfig};
use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_window_state::Builder::default().build())
    .plugin(tauri_plugin_sql::Builder::default().build())
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }

      // Initialize platform configuration
      let platform_config = PlatformConfig::new();
      if let Err(e) = platform_config.ensure_directories() {
        log::error!("Failed to create platform directories: {}", e);
        return Err(Box::new(e).into());
      }
      
      // Use platform-specific database path
      let database_path = std::path::PathBuf::from(platform_config.database_path());
      log::info!("Database path: {}", database_path.display());
      let app_handle = app.handle().clone();
      
      // Store platform config in app state
      app.manage(Arc::new(platform_config.clone()));
      
      // Initialize privacy manager with strict local-only enforcement
      tauri::async_runtime::spawn(async {
        let privacy_config = PrivacyConfig {
          enforce_local_only: true,
          allow_optional_external: false,
          enable_audit_logging: true,
          audit_log_retention_days: 90,
        };
        
        if let Err(e) = initialize_privacy_manager(Some(privacy_config)).await {
          log::error!("Failed to initialize privacy manager: {}", e);
        } else {
          log::info!("Privacy manager initialized with local-only enforcement");
        }
      });
      
      // Initialize AI service with platform-specific Ollama host
      match AIService::new(Some(platform_config.default_ollama_host.clone())) {
        Ok(ai_service) => {
          app.manage(Arc::new(ai_service));
          log::info!("AI service initialized");
        }
        Err(e) => {
          log::warn!("AI service initialization failed: {}", e);
          // Continue without AI - it's not critical for basic functionality
        }
      }
      
      tauri::async_runtime::spawn(async move {
        let mut db_path = database_path;
        let mut pool_result = initialize_database(&db_path).await;
        
        // If primary database path fails, try fallback in current directory
        if pool_result.is_err() {
          log::warn!("Primary database path failed, trying fallback location");
          db_path = std::path::PathBuf::from("./prescription_data/prescription.db");
          
          // Ensure fallback directory exists
          if let Some(parent) = db_path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
              log::error!("Failed to create fallback directory: {}", e);
            }
          }
          
          pool_result = initialize_database(&db_path).await;
        }
        
        match pool_result {
          Ok(pool) => {
            app_handle.manage(Arc::new(Mutex::new(pool.clone())));
            log::info!("Database initialized successfully at: {}", db_path.display());
            
            // Initialize search service
            match SearchService::new(pool).await {
              Ok(search_service) => {
                app_handle.manage(Arc::new(Mutex::new(search_service)));
                log::info!("Search service initialized successfully");
              }
              Err(e) => {
                log::warn!("Search service initialization failed: {}", e);
                // Continue without search - it's not critical for basic functionality
              }
            }
          }
          Err(e) => {
            log::error!("Failed to initialize database at all locations: {}", e);
            std::process::exit(1);
          }
        }
      });

      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      create_entry,
      get_entry,
      list_entries,
      update_entry,
      delete_entry,
      search_entries,
      get_recent_entries,
      get_entries_content,
      read_entry_content,
      write_entry_content,
      create_tag,
      list_tags,
      add_tag_to_entry,
      get_entry_tags,
      create_folder,
      get_folder,
      list_folders,
      get_folder_tree,
      update_folder,
      delete_folder,
      get_folder_entries,
      move_entry_to_folder,
      toggle_entry_favorite,
      set_entry_favorite,
      get_favorite_entries,
      get_favorites_count,
      database_health_check,
      schedule_entry_autosave,
      flush_pending_saves,
      check_database_integrity,
      quick_integrity_check,
      get_database_performance_report,
      analyze_query_performance,
      optimize_database_indexes,
      ai_health_check,
      ai_get_status,
      ai_list_models,
      ai_generate_embeddings,
      ai_chat_completion,
      ai_analyze_content,
      ai_set_default_model,
      ai_set_embedding_model,
      ai_get_circuit_state,
      search_content,
      get_search_suggestions,
      get_search_facets,
      search_health_check,
      get_search_cache_stats,
      clear_search_cache,
      cleanup_search_cache,
      get_search_performance_metrics,
      get_search_performance_report,
      get_slow_search_queries,
      get_popular_search_queries,
      queue_entry_for_indexing,
      queue_entry_for_removal,
      queue_entry_for_update,
      get_indexing_stats,
      get_indexing_task_status,
      clear_indexing_queue,
      get_platform_info,
      validate_file_path,
      normalize_file_path,
      get_platform_directories,
      get_privacy_stats,
      get_privacy_config,
      update_privacy_config,
      generate_privacy_report,
      get_audit_log,
      get_external_requests,
      verify_local_data_sources,
      cleanup_audit_log,
      test_privacy_enforcement,
      record_privacy_operation
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
