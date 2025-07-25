//! AI-related Tauri command handlers

use crate::ai::{AIService, ChatMessage, ChatOptions, service::ContentAnalysis};
use std::sync::Arc;
use tauri::State;

/// AI service state
type AIServiceState = Arc<AIService>;

/// Check AI service health
#[tauri::command]
pub async fn ai_health_check(
    ai_service: State<'_, AIServiceState>,
) -> Result<crate::ai::AIServiceStatus, String> {
    ai_service.check_health()
        .await
        .map_err(|e| e.to_string())
}

/// Get AI service status
#[tauri::command]
pub async fn ai_get_status(
    ai_service: State<'_, AIServiceState>,
) -> Result<crate::ai::AIServiceStatus, String> {
    Ok(ai_service.get_status().await)
}

/// List available AI models
#[tauri::command]
pub async fn ai_list_models(
    ai_service: State<'_, AIServiceState>,
) -> Result<Vec<crate::ai::ModelInfo>, String> {
    ai_service.list_models()
        .await
        .map_err(|e| e.to_string())
}

/// Generate embeddings for text
#[tauri::command]
pub async fn ai_generate_embeddings(
    ai_service: State<'_, AIServiceState>,
    texts: Vec<String>,
) -> Result<Vec<Vec<f32>>, String> {
    ai_service.generate_embeddings(texts)
        .await
        .map_err(|e| e.to_string())
}

/// Chat completion
#[tauri::command]
pub async fn ai_chat_completion(
    ai_service: State<'_, AIServiceState>,
    messages: Vec<ChatMessage>,
    options: Option<ChatOptions>,
) -> Result<crate::ai::ChatResponse, String> {
    ai_service.chat_completion(messages, options)
        .await
        .map_err(|e| e.to_string())
}

/// Analyze content with AI
#[tauri::command]
pub async fn ai_analyze_content(
    ai_service: State<'_, AIServiceState>,
    content: String,
) -> Result<ContentAnalysis, String> {
    ai_service.analyze_content(&content)
        .await
        .map_err(|e| e.to_string())
}

/// Set default chat model
#[tauri::command]
pub async fn ai_set_default_model(
    ai_service: State<'_, AIServiceState>,
    model: String,
) -> Result<(), String> {
    ai_service.set_default_model(model).await;
    Ok(())
}

/// Set embedding model
#[tauri::command]
pub async fn ai_set_embedding_model(
    ai_service: State<'_, AIServiceState>,
    model: String,
) -> Result<(), String> {
    ai_service.set_embedding_model(model).await;
    Ok(())
}

/// Get circuit breaker state
#[tauri::command]
pub async fn ai_get_circuit_state(
    ai_service: State<'_, AIServiceState>,
) -> Result<String, String> {
    let state = ai_service.get_circuit_state().await;
    Ok(format!("{:?}", state))
}