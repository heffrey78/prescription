mod database;
mod commands;
mod ai;
mod search;

use database::initialize_database;
use commands::*;
use ai::AIService;
use search::SearchService;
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

      // Get app data directory and initialize database
      let app_data_dir = app
        .path()
        .app_data_dir()
        .expect("Failed to get app data directory");

      let database_path = app_data_dir.join("prescription.db");
      let app_handle = app.handle().clone();
      
      // Initialize AI service
      match AIService::new(None) {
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
        match initialize_database(&database_path).await {
          Ok(pool) => {
            app_handle.manage(Arc::new(Mutex::new(pool.clone())));
            log::info!("Database initialized successfully");
            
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
            log::error!("Failed to initialize database: {}", e);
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
      create_tag,
      list_tags,
      add_tag_to_entry,
      get_entry_tags,
      database_health_check,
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
      search_health_check
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
