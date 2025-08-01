<script lang="ts">
  import { createEventDispatcher, onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { Carta, MarkdownEditor } from 'carta-md';
  import { code } from '@cartamd/plugin-code';
  import DOMPurify from 'dompurify';
  
  // Import styles
  import 'carta-md/default.css';
  import '@cartamd/plugin-code/default.css';
  
  // Markdown editor reference
  let markdownEditor: MarkdownEditor;
  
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
    content_path: string;
    content_hash: string;
    folder_id: string | null;
    word_count: number | null;
    character_count: number | null;
  }

  export let entry: Entry | null = null;
  export let visible = false;
  export let folderId: string | null = null;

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
  let showPreview = false;

  // Initialize Carta with DOMPurify sanitization
  const carta = new Carta({
    sanitizer: DOMPurify.sanitize,
    extensions: [
      code({
        theme: 'github-dark',
        languages: ['javascript', 'typescript', 'python', 'rust', 'html', 'css', 'json', 'markdown', 'bash', 'sql']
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

  // Auto-save functionality with transaction safety
  $: if ((content || title) && entry) {
    triggerAutoSave();
  }

  function triggerAutoSave() {
    if (autoSaveTimeout) {
      clearTimeout(autoSaveTimeout);
    }
    autoSaveTimeout = setTimeout(() => {
      if (entry) {
        autoSave();
      }
    }, 2000); // Auto-save after 2 seconds of inactivity
  }

  async function autoSave() {
    if (!entry || saving) return;
    
    try {
      const contentHash = content ? generateHash(content) : null;
      
      await invoke('schedule_entry_autosave', { 
        entryId: entry.id,
        title: title.trim() || null,
        content: content || null,
        contentHash: contentHash,
        wordCount: content ? wordCount : null,
        characterCount: content ? characterCount : null
      });
    } catch (e) {
      console.warn('Auto-save scheduling failed:', e);
    }
  }

  // Flush any pending saves before closing or navigating away
  async function flushPendingSaves() {
    try {
      await invoke('flush_pending_saves');
    } catch (e) {
      console.warn('Failed to flush pending saves:', e);
    }
  }

  async function loadContent() {
    if (!entry?.content_path) {
      content = '';
      return;
    }
    
    try {
      const loadedContent = await invoke('read_entry_content', {
        contentPath: entry.content_path
      });
      content = loadedContent || '';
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
          content: content,
          contentHash: contentHash,
          wordCount: wordCount,
          characterCount: characterCount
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
          content_path: `entries/${Date.now()}_${title.trim().replace(/[^a-zA-Z0-9]/g, '_').toLowerCase()}.md`,
          content_hash: contentHash,
          folder_id: folderId,
          word_count: wordCount,
          character_count: characterCount
        };

        const createdEntry = await invoke('create_entry', {
          newEntry: newEntry,
          content: content
        });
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
    // Flush any pending saves before closing
    flushPendingSaves();
    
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

  // Markdown formatting functions
  function insertFormatting(before: string, after: string = '', placeholder: string = '') {
    // Get the textarea from the Carta editor
    const textarea = document.querySelector('.carta-input') as HTMLTextAreaElement;
    if (!textarea) {
      // Fallback: insert at end of content
      content = content + before + placeholder + after;
      return;
    }
    
    const start = textarea.selectionStart;
    const end = textarea.selectionEnd;
    const selectedText = content.substring(start, end);
    const replacement = selectedText || placeholder;
    
    const newText = content.substring(0, start) + before + replacement + after + content.substring(end);
    content = newText;
    
    // Set cursor position
    setTimeout(() => {
      const newPosition = start + before.length + replacement.length;
      textarea.setSelectionRange(newPosition, newPosition);
      textarea.focus();
    }, 0);
  }

  function insertTable() {
    const tableMarkdown = `\n| Column 1 | Column 2 | Column 3 |\n|----------|----------|----------|\n| Row 1    | Data     | Data     |\n| Row 2    | Data     | Data     |\n\n`;
    insertFormatting(tableMarkdown);
  }

  function insertLink() {
    insertFormatting('[', '](https://)', 'Link text');
  }

  function insertImage() {
    insertFormatting('![', '](path/to/image.png)', 'Alt text');
  }

  function togglePreview() {
    showPreview = !showPreview;
  }

  // Enhanced keyboard shortcuts
  function handleKeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey) {
      switch (event.key) {
        case 's':
          event.preventDefault();
          save();
          break;
        case 'Escape':
          event.preventDefault();
          close();
          break;
        case 'b':
          event.preventDefault();
          insertFormatting('**', '**', 'bold text');
          break;
        case 'i':
          event.preventDefault();
          insertFormatting('*', '*', 'italic text');
          break;
        case 'k':
          event.preventDefault();
          insertLink();
          break;
        case 'p':
          event.preventDefault();
          togglePreview();
          break;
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
          
          <!-- Formatting Toolbar -->
          <div class="toolbar">
            <div class="toolbar-group">
              <button type="button" class="toolbar-btn" on:click={() => insertFormatting('**', '**', 'bold text')} title="Bold (Ctrl+B)">
                <strong>B</strong>
              </button>
              <button type="button" class="toolbar-btn" on:click={() => insertFormatting('*', '*', 'italic text')} title="Italic (Ctrl+I)">
                <em>I</em>
              </button>
              <button type="button" class="toolbar-btn" on:click={() => insertFormatting('`', '`', 'code')} title="Inline Code">
                <code>&lt;/&gt;</code>
              </button>
            </div>
            
            <div class="toolbar-group">
              <button type="button" class="toolbar-btn" on:click={() => insertFormatting('## ', '', 'Heading')} title="Heading">
                H2
              </button>
              <button type="button" class="toolbar-btn" on:click={() => insertFormatting('- ', '', 'List item')} title="Bullet List">
                •
              </button>
              <button type="button" class="toolbar-btn" on:click={() => insertFormatting('1. ', '', 'List item')} title="Numbered List">
                1.
              </button>
            </div>
            
            <div class="toolbar-group">
              <button type="button" class="toolbar-btn" on:click={insertLink} title="Link (Ctrl+K)">
                🔗
              </button>
              <button type="button" class="toolbar-btn" on:click={insertImage} title="Image">
                🖼️
              </button>
              <button type="button" class="toolbar-btn" on:click={insertTable} title="Table">
                ⊞
              </button>
            </div>
            
            <div class="toolbar-group">
              <button type="button" class="toolbar-btn" on:click={() => insertFormatting('```\n', '\n```', 'code block')} title="Code Block">
                &#123; &#125;
              </button>
              <button type="button" class="toolbar-btn" on:click={() => insertFormatting('> ', '', 'Quote')} title="Quote">
                ❝
              </button>
            </div>
            
            <div class="toolbar-group ml-auto">
              <button type="button" class="toolbar-btn" class:active={showPreview} on:click={togglePreview} title="Toggle Preview (Ctrl+P)">
                👁️
              </button>
            </div>
          </div>
          
          <div class="editor-container" class:split-view={showPreview}>
            <div class="editor-pane">
              <div class="carta-container">
                <MarkdownEditor bind:value={content} {carta} bind:this={markdownEditor} />
              </div>
            </div>
            
            {#if showPreview}
              <div class="preview-pane">
                <div class="preview-content">
                  {@html DOMPurify.sanitize(carta.render(content))}
                </div>
              </div>
            {/if}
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
    @apply w-full px-3 py-2 rounded-lg text-base border border-surface-300 dark:border-surface-600;
    @apply bg-white dark:bg-surface-800 text-surface-900 dark:text-surface-100;
    @apply transition-colors duration-200;
  }

  .form-group input:focus {
    @apply outline-none ring-2 ring-primary-500/20;
  }

  .toolbar {
    @apply flex items-center gap-2 p-2 bg-surface-50 dark:bg-surface-700;
    @apply border border-surface-300 dark:border-surface-600 rounded-t-lg;
    @apply border-b-0;
  }

  .toolbar-group {
    @apply flex items-center gap-1;
  }

  .toolbar-group.ml-auto {
    margin-left: auto;
  }

  .toolbar-btn {
    @apply px-3 py-1.5 text-sm rounded border-none cursor-pointer;
    @apply bg-transparent hover:bg-surface-200 dark:hover:bg-surface-600;
    @apply text-surface-700 dark:text-surface-300;
    @apply transition-colors duration-150;
    @apply flex items-center justify-center min-w-[32px];
  }

  .toolbar-btn:hover {
    @apply bg-surface-200 dark:bg-surface-600;
  }

  .toolbar-btn.active {
    @apply bg-primary-100 dark:bg-primary-900 text-primary-700 dark:text-primary-300;
  }

  .editor-container {
    @apply flex;
  }

  .editor-container.split-view {
    @apply gap-4;
  }

  .editor-pane {
    @apply flex-1;
  }

  .preview-pane {
    @apply flex-1 border border-surface-300 dark:border-surface-600 rounded-lg;
    @apply bg-white dark:bg-surface-800;
  }

  .preview-content {
    @apply p-4 prose prose-sm max-w-none;
    @apply dark:prose-invert;
  }

  .carta-container {
    @apply min-h-[400px] rounded-b-lg border border-surface-300 dark:border-surface-600;
    @apply border-t-0;
  }

  .editor-container.split-view .carta-container {
    @apply rounded-lg border-t border-surface-300 dark:border-surface-600;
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
    @apply bg-primary-500 hover:bg-primary-600 text-white;
    @apply disabled:bg-primary-300 disabled:cursor-not-allowed;
  }

  .cancel-button {
    @apply bg-surface-200 hover:bg-surface-300 text-surface-700;
    @apply dark:bg-surface-700 dark:hover:bg-surface-600 dark:text-surface-200;
  }

  .delete-button {
    @apply bg-red-600 hover:bg-red-700 text-white;
    @apply disabled:bg-red-300 disabled:cursor-not-allowed;
    @apply transition-colors duration-200;
  }
</style>