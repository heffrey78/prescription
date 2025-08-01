// Auto-save global store and utilities
import { invoke } from '@tauri-apps/api/core';

let globalFlushOnExit = false;

// Initialize global auto-save handling
export function initializeAutoSave() {
  if (globalFlushOnExit) return; // Already initialized
  
  globalFlushOnExit = true;
  
  // Handle browser beforeunload
  if (typeof window !== 'undefined') {
    window.addEventListener('beforeunload', async (event) => {
      try {
        await invoke('flush_pending_saves');
      } catch (e) {
        console.warn('Failed to flush saves before unload:', e);
      }
    });
  }
  
  // Handle Tauri app close
  if (typeof window !== 'undefined' && '__TAURI__' in window) {
    // Note: This would need to be handled by the Tauri backend
    // when the application is closing
  }
}

// Utility function to flush saves on demand
export async function flushPendingSaves(): Promise<string[]> {
  try {
    return await invoke('flush_pending_saves');
  } catch (e) {
    console.error('Failed to flush pending saves:', e);
    return [];
  }
}

// Utility function to schedule auto-save
export async function scheduleAutoSave(
  entryId: string,
  title?: string,
  content?: string,
  contentHash?: string,
  wordCount?: number,
  characterCount?: number
): Promise<void> {
  try {
    await invoke('schedule_entry_autosave', {
      entryId,
      title: title || null,
      content: content || null,
      contentHash: contentHash || null,
      wordCount: wordCount || null,
      characterCount: characterCount || null
    });
  } catch (e) {
    console.error('Failed to schedule auto-save:', e);
    throw e;
  }
}