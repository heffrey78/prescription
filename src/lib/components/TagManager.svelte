<script lang="ts">
  import { createEventDispatcher, onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  
  interface Tag {
    id: string;
    name: string;
    color: string | null;
    created_at: string;
  }

  interface NewTag {
    name: string;
    color: string | null;
  }

  export let entryId: string | null = null;
  export let visible = false;

  const dispatch = createEventDispatcher<{
    close: void;
    tagsUpdated: Tag[];
  }>();

  let allTags: Tag[] = [];
  let entryTags: Tag[] = [];
  let loading = false;
  let error = '';
  let newTagName = '';
  let newTagColor = '#3b82f6';

  const tagColors = [
    '#3b82f6', // blue
    '#10b981', // emerald
    '#f59e0b', // amber
    '#ef4444', // red
    '#8b5cf6', // violet
    '#06b6d4', // cyan
    '#84cc16', // lime
    '#f97316', // orange
    '#ec4899', // pink
    '#6b7280'  // gray
  ];

  async function loadTags() {
    loading = true;
    error = '';

    try {
      allTags = await invoke('list_tags');
      
      if (entryId) {
        entryTags = await invoke('get_entry_tags', { entryId: entryId });
      }
    } catch (e) {
      error = `Failed to load tags: ${e}`;
      console.error('Error loading tags:', e);
    } finally {
      loading = false;
    }
  }

  async function createTag() {
    if (!newTagName.trim()) return;

    try {
      const newTag: NewTag = {
        name: newTagName.trim(),
        color: newTagColor
      };

      const createdTag = await invoke('create_tag', { newTag: newTag });
      allTags = [...allTags, createdTag];
      newTagName = '';
      newTagColor = tagColors[0];
    } catch (e) {
      error = `Failed to create tag: ${e}`;
      console.error('Error creating tag:', e);
    }
  }

  async function addTagToEntry(tag: Tag) {
    if (!entryId) return;

    try {
      await invoke('add_tag_to_entry', {
        entryId: entryId,
        tagId: tag.id
      });

      entryTags = [...entryTags, tag];
      dispatch('tagsUpdated', entryTags);
    } catch (e) {
      error = `Failed to add tag to entry: ${e}`;
      console.error('Error adding tag to entry:', e);
    }
  }

  async function removeTagFromEntry(tag: Tag) {
    if (!entryId) return;

    try {
      // Note: This would need a corresponding Tauri command for removing tags
      // For now, we'll just update the local state
      entryTags = entryTags.filter(t => t.id !== tag.id);
      dispatch('tagsUpdated', entryTags);
    } catch (e) {
      error = `Failed to remove tag from entry: ${e}`;
      console.error('Error removing tag from entry:', e);
    }
  }

  function isTagOnEntry(tag: Tag): boolean {
    return entryTags.some(t => t.id === tag.id);
  }

  function close() {
    visible = false;
    newTagName = '';
    newTagColor = tagColors[0];
    error = '';
    dispatch('close');
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      close();
    } else if (event.key === 'Enter' && event.target === document.querySelector('#new-tag-name')) {
      event.preventDefault();
      createTag();
    }
  }

  onMount(() => {
    if (visible) {
      loadTags();
    }
  });

  $: if (visible) {
    loadTags();
  }
</script>

{#if visible}
  <div class="modal-overlay" role="dialog" on:click={close} on:keydown={handleKeydown} tabindex="0" aria-labelledby="tag-manager-title">
    <div class="modal" role="document" on:click|stopPropagation on:keydown={() => {}}>
      <div class="modal-header">
        <h2 id="tag-manager-title">Manage Tags</h2>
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
        <!-- Create New Tag -->
        <div class="section">
          <h3>Create New Tag</h3>
          <div class="new-tag-form">
            <input
              id="new-tag-name"
              type="text"
              bind:value={newTagName}
              placeholder="Tag name..."
              maxlength="50"
            />
            <div class="color-picker">
              {#each tagColors as color}
                <button
                  class="color-option"
                  class:selected={newTagColor === color}
                  style="background-color: {color}"
                  on:click={() => newTagColor = color}
                  aria-label="Select {color} color"
                  title="Select color"
                ></button>
              {/each}
            </div>
            <button
              class="create-button"
              on:click={createTag}
              disabled={!newTagName.trim()}
            >
              Create
            </button>
          </div>
        </div>

        {#if entryId}
          <!-- Entry Tags -->
          <div class="section">
            <h3>Tags on this Entry</h3>
            {#if entryTags.length === 0}
              <p class="empty-message">No tags on this entry yet.</p>
            {:else}
              <div class="tag-grid">
                {#each entryTags as tag (tag.id)}
                  <div class="tag-item entry-tag">
                    <span
                      class="tag-badge"
                      style="background-color: {tag.color || '#6b7280'}"
                    >
                      {tag.name}
                    </span>
                    <button
                      class="remove-button"
                      on:click={() => removeTagFromEntry(tag)}
                      title="Remove from entry"
                    >
                      ×
                    </button>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/if}

        <!-- All Tags -->
        <div class="section">
          <h3>All Tags</h3>
          {#if loading}
            <p class="loading-message">Loading tags...</p>
          {:else if allTags.length === 0}
            <p class="empty-message">No tags created yet. Create your first tag above!</p>
          {:else}
            <div class="tag-grid">
              {#each allTags as tag (tag.id)}
                <div class="tag-item" class:on-entry={isTagOnEntry(tag)}>
                  <span
                    class="tag-badge"
                    style="background-color: {tag.color || '#6b7280'}"
                  >
                    {tag.name}
                  </span>
                  {#if entryId && !isTagOnEntry(tag)}
                    <button
                      class="add-button"
                      on:click={() => addTagToEntry(tag)}
                      title="Add to entry"
                    >
                      +
                    </button>
                  {/if}
                  {#if isTagOnEntry(tag)}
                    <span class="on-entry-indicator" title="On this entry">✓</span>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      <div class="modal-footer">
        <button class="close-footer-button" on:click={close}>
          Close
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-overlay {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    background: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    padding: 1rem;
  }

  .modal {
    background: white;
    border-radius: 8px;
    box-shadow: 0 20px 25px -5px rgba(0, 0, 0, 0.1);
    width: 100%;
    max-width: 650px;
    max-height: 90vh;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .modal-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 1.5rem;
    border-bottom: 1px solid #e5e7eb;
    background: #f9fafb;
  }

  .modal-header h2 {
    color: #1f2937;
    font-size: 1.5rem;
    font-weight: 600;
    margin: 0;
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

  .section {
    margin-bottom: 2rem;
  }

  .section:last-child {
    margin-bottom: 0;
  }

  .section h3 {
    color: #374151;
    font-size: 1.125rem;
    font-weight: 600;
    margin: 0 0 1rem 0;
  }

  .new-tag-form {
    display: flex;
    gap: 1rem;
    align-items: center;
    flex-wrap: wrap;
  }

  .new-tag-form input {
    flex: 1;
    min-width: 150px;
    padding: 0.5rem 0.75rem;
    border: 1px solid #d1d5db;
    border-radius: 6px;
    font-size: 0.875rem;
  }

  .new-tag-form input:focus {
    outline: none;
    border-color: #3b82f6;
    box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.1);
  }

  .color-picker {
    display: flex;
    gap: 0.25rem;
  }

  .color-option {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .color-option:hover {
    transform: scale(1.1);
  }

  .color-option.selected {
    border-color: #1f2937;
    box-shadow: 0 0 0 2px white, 0 0 0 4px #1f2937;
  }

  .create-button {
    background: #3b82f6;
    color: white;
    border: none;
    padding: 0.5rem 1rem;
    border-radius: 6px;
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.2s ease;
  }

  .create-button:hover:not(:disabled) {
    background: #2563eb;
  }

  .create-button:disabled {
    background: #d1d5db;
    cursor: not-allowed;
  }

  .tag-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .tag-item {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    background: #f9fafb;
    border: 1px solid #e5e7eb;
    border-radius: 6px;
    padding: 0.5rem;
    transition: all 0.2s ease;
  }

  .tag-item:hover {
    background: #f3f4f6;
  }

  .tag-item.on-entry {
    background: #ecfdf5;
    border-color: #10b981;
  }

  .tag-item.entry-tag {
    background: #dbeafe;
    border-color: #3b82f6;
  }

  .tag-badge {
    color: white;
    padding: 0.25rem 0.5rem;
    border-radius: 4px;
    font-size: 0.75rem;
    font-weight: 500;
  }

  .add-button,
  .remove-button {
    background: none;
    border: none;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    font-size: 0.875rem;
    font-weight: bold;
    transition: all 0.2s ease;
  }

  .add-button {
    color: #10b981;
    background: #ecfdf5;
  }

  .add-button:hover {
    background: #d1fae5;
  }

  .remove-button {
    color: #ef4444;
    background: #fef2f2;
  }

  .remove-button:hover {
    background: #fee2e2;
  }

  .on-entry-indicator {
    color: #10b981;
    font-weight: bold;
    font-size: 0.75rem;
  }

  .empty-message,
  .loading-message {
    color: #6b7280;
    font-style: italic;
    text-align: center;
    padding: 1rem;
  }

  .modal-footer {
    padding: 1.5rem;
    border-top: 1px solid #e5e7eb;
    background: #f9fafb;
    text-align: center;
  }

  .close-footer-button {
    background: #6b7280;
    color: white;
    border: none;
    padding: 0.5rem 1.5rem;
    border-radius: 6px;
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.2s ease;
  }

  .close-footer-button:hover {
    background: #4b5563;
  }
</style>