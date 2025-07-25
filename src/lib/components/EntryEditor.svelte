<script lang="ts">
  import { createEventDispatcher, onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { Carta, MarkdownEditor } from 'carta-md';
  import { code } from '@cartamd/plugin-code';
  import DOMPurify from 'dompurify';
  
  // Import styles
  import 'carta-md/default.css';
  import '@cartamd/plugin-code/default.css';
  
  interface Entry {
    id: string;
    title: string;
    content_path: string | null;
    content_hash: string | null;
    word_count: number | null;
    character_count: number | null;
    created_at: string;
    updated_at: string;
    archived: boolean;
  }

  interface NewEntry {
    title: string;
    content_path: string | null;
    content_hash: string | null;
    word_count: number | null;
    character_count: number | null;
  }

  export let entry: Entry | null = null;
  export let visible = false;

  const dispatch = createEventDispatcher<{
    close: void;
    saved: Entry;
    deleted: string;
  }>();

  let title = '';
  let content = '';
  let saving = false;
  let deleting = false;
  let error = '';
  let autoSaveTimeout: NodeJS.Timeout | null = null;

  // Initialize Carta with DOMPurify sanitization
  const carta = new Carta({
    sanitizer: DOMPurify.sanitize,
    extensions: [
      code({
        theme: 'github-dark'
      })
    ]
  });

  $: if (entry) {
    title = entry.title;
    loadContent();
  } else {
    title = '';
    content = '';
  }

  $: wordCount = content.trim() ? content.trim().split(/\s+/).length : 0;
  $: characterCount = content.length;

  // Auto-save functionality
  $: if (content && entry) {
    triggerAutoSave();
  }

  function triggerAutoSave() {
    if (autoSaveTimeout) {
      clearTimeout(autoSaveTimeout);
    }
    autoSaveTimeout = setTimeout(() => {
      if (entry && content) {
        autoSave();
      }
    }, 2000); // Auto-save after 2 seconds of inactivity
  }

  async function autoSave() {
    if (!entry || saving) return;
    
    try {
      await invoke('update_entry_content', { 
        id: entry.id, 
        content,
        wordCount,
        characterCount 
      });
    } catch (e) {
      console.warn('Auto-save failed:', e);
    }
  }

  async function loadContent() {
    if (!entry?.content_path) {
      content = '';
      return;
    }
    
    try {
      // In a real implementation, we'd load from the file system
      // For now, we'll use placeholder content
      content = `# ${entry.title}\n\nContent for entry ${entry.id}...`;
    } catch (e) {
      console.error('Failed to load content:', e);
      content = '';
    }
  }

  async function save() {
    if (!title.trim()) {
      error = 'Title is required';
      return;
    }

    saving = true;
    error = '';

    try {
      const contentHash = generateHash(content);
      
      if (entry) {
        // Update existing entry
        const updated = await invoke('update_entry', {
          id: entry.id,
          title: title.trim(),
          contentPath: entry.content_path,
          contentHash,
          wordCount,
          characterCount
        });

        if (updated) {
          const updatedEntry: Entry = {
            ...entry,
            title: title.trim(),
            content_hash: contentHash,
            word_count: wordCount,
            character_count: characterCount,
            updated_at: new Date().toISOString()
          };
          dispatch('saved', updatedEntry);
        }
      } else {
        // Create new entry
        const newEntry: NewEntry = {
          title: title.trim(),
          content_path: null, // Would be set after saving content to file
          content_hash: contentHash,
          word_count: wordCount,
          character_count: characterCount
        };

        const createdEntry = await invoke('create_entry', { newEntry });
        dispatch('saved', createdEntry);
      }

      close();
    } catch (e) {
      error = `Failed to save entry: ${e}`;
      console.error('Error saving entry:', e);
    } finally {
      saving = false;
    }
  }

  async function deleteEntry() {
    if (!entry) return;

    const confirmed = confirm(`Are you sure you want to delete "${entry.title}"?`);
    if (!confirmed) return;

    deleting = true;
    error = '';

    try {
      const deleted = await invoke('delete_entry', { id: entry.id });
      if (deleted) {
        dispatch('deleted', entry.id);
        close();
      }
    } catch (e) {
      error = `Failed to delete entry: ${e}`;
      console.error('Error deleting entry:', e);
    } finally {
      deleting = false;
    }
  }

  function close() {
    visible = false;
    title = '';
    content = '';
    error = '';
    
    // Cleanup auto-save timeout
    if (autoSaveTimeout) {
      clearTimeout(autoSaveTimeout);
      autoSaveTimeout = null;
    }
    
    dispatch('close');
  }

  function generateHash(text: string): string {
    // Simple hash function - in production, use crypto API
    let hash = 0;
    for (let i = 0; i < text.length; i++) {
      const char = text.charCodeAt(i);
      hash = ((hash << 5) - hash) + char;
      hash = hash & hash; // Convert to 32-bit integer
    }
    return hash.toString(16);
  }

  // Keyboard shortcuts
  function handleKeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey) {
      if (event.key === 's') {
        event.preventDefault();
        save();
      } else if (event.key === 'Escape') {
        event.preventDefault();
        close();
      }
    }
  }
</script>

{#if visible}
  <div class="modal-overlay" role="dialog" on:click={close} on:keydown={handleKeydown}>
    <div class="modal" role="document" on:click|stopPropagation on:keydown={() => {}}>
      <div class="modal-header">
        <h2>{entry ? 'Edit Entry' : 'New Entry'}</h2>
        <button class="close-button" on:click={close} title="Close (Esc)">
          ×
        </button>
      </div>

      {#if error}
        <div class="error">
          {error}
        </div>
      {/if}

      <div class="modal-content">
        <div class="form-group">
          <label for="title">Title</label>
          <input
            id="title"
            type="text"
            bind:value={title}
            placeholder="Enter entry title..."
            required
          />
        </div>

        <div class="form-group">
          <label for="content">Content</label>
          <div class="carta-container">
            <MarkdownEditor bind:value={content} {carta} />
          </div>
        </div>

        <div class="stats">
          <span class="stat">Words: {wordCount}</span>
          <span class="stat">Characters: {characterCount}</span>
        </div>
      </div>

      <div class="modal-footer">
        <div class="footer-left">
          {#if entry}
            <button
              class="delete-button"
              on:click={deleteEntry}
              disabled={deleting}
              title="Delete entry"
            >
              {deleting ? 'Deleting...' : 'Delete'}
            </button>
          {/if}
        </div>

        <div class="footer-right">
          <button class="cancel-button" on:click={close}>
            Cancel
          </button>
          <button
            class="save-button"
            on:click={save}
            disabled={saving || !title.trim()}
            title="Save (Ctrl+S)"
          >
            {saving ? 'Saving...' : 'Save'}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-overlay {
    @apply fixed inset-0 bg-black/50 dark:bg-black/70;
    @apply flex items-center justify-center z-50 p-4;
    backdrop-filter: blur(4px);
  }

  .modal {
    @apply bg-white dark:bg-surface-800 rounded-xl shadow-2xl;
    @apply w-full max-w-4xl max-h-[90vh] overflow-hidden;
    @apply flex flex-col;
  }

  .modal-header {
    @apply flex justify-between items-center p-6;
    @apply border-b border-surface-200 dark:border-surface-700;
    @apply bg-surface-50 dark:bg-surface-800/50;
  }

  .modal-header h2 {
    @apply text-surface-900 dark:text-surface-50 text-xl font-semibold m-0;
  }

  .close-button {
    background: none;
    border: none;
    font-size: 1.5rem;
    color: #6b7280;
    cursor: pointer;
    padding: 0.25rem;
    line-height: 1;
    border-radius: 4px;
    transition: all 0.2s ease;
  }

  .close-button:hover {
    background: #e5e7eb;
    color: #374151;
  }

  .error {
    background: #fef2f2;
    color: #b91c1c;
    padding: 1rem 1.5rem;
    border-bottom: 1px solid #fecaca;
  }

  .modal-content {
    flex: 1;
    padding: 1.5rem;
    overflow-y: auto;
  }

  .form-group {
    margin-bottom: 1.5rem;
  }

  .form-group label {
    display: block;
    color: #374151;
    font-weight: 500;
    margin-bottom: 0.5rem;
  }

  .form-group input {
    @apply form-input w-full px-3 py-2 rounded-lg text-base;
    @apply transition-colors duration-200;
  }

  .form-group input:focus {
    @apply outline-none ring-2 ring-primary-500/20;
  }

  .carta-container {
    @apply min-h-[400px] rounded-lg border border-surface-300 dark:border-surface-600;
  }

  /* Carta editor styling */
  :global(.carta-font-code) {
    font-family: 'SF Mono', Monaco, 'Cascadia Code', 'Roboto Mono', Consolas, 'Courier New', monospace;
    font-size: 0.95rem;
    line-height: 1.4;
    letter-spacing: normal;
  }

  :global(.carta-editor) {
    @apply bg-white dark:bg-surface-800 text-surface-900 dark:text-surface-100;
  }

  :global(.carta-input) {
    @apply bg-transparent text-surface-900 dark:text-surface-100;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }

  .stats {
    display: flex;
    gap: 1rem;
    color: #6b7280;
    font-size: 0.875rem;
    margin-top: 0.5rem;
  }

  .modal-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 1.5rem;
    border-top: 1px solid #e5e7eb;
    background: #f9fafb;
  }

  .footer-left,
  .footer-right {
    display: flex;
    gap: 0.75rem;
  }

  button {
    padding: 0.5rem 1rem;
    border-radius: 6px;
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.2s ease;
    border: 1px solid transparent;
  }

  .save-button {
    @apply btn-primary;
  }

  .cancel-button {
    @apply btn-secondary;
  }

  .delete-button {
    @apply bg-red-600 hover:bg-red-700 text-white;
    @apply disabled:bg-red-300 disabled:cursor-not-allowed;
    @apply transition-colors duration-200;
  }
</style>