<script lang="ts">
  import { onMount, createEventDispatcher } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  
  interface Entry {
    id: string;
    title: string;
    content_path: string | null;
    content_hash: string | null;
    word_count: number | null;
    character_count: number | null;
    created_at: string;
    updated_at: string;
    is_archived: boolean;
    is_favorite: boolean;
  }

  export let folderId: string | null = null;

  const dispatch = createEventDispatcher();

  let entries: Entry[] = [];
  let loading = false;
  let error = '';
  let currentPage = 0;
  let pageSize = 20;
  let includeArchived = false;
  let selectedEntries = new Set<string>();
  let bulkActionMode = false;

  $: if (folderId !== undefined) {
    loadEntries();
  }

  async function loadEntries() {
    loading = true;
    error = '';
    
    console.log('Loading entries with folderId:', folderId);
    
    try {
      if (folderId === null) {
        // Load all entries
        console.log('Loading all entries...');
        entries = await invoke('list_entries', {
          limit: pageSize,
          offset: currentPage * pageSize,
          includeArchived
        });
      } else {
        // Load entries from specific folder
        console.log('Loading entries from folder:', folderId);
        entries = await invoke('get_folder_entries', {
          folderId: folderId,
          limit: pageSize,
          offset: currentPage * pageSize,
          includeArchived
        });
      }
      console.log('Loaded entries:', entries.length);
    } catch (e) {
      error = `Failed to load entries: ${e}`;
      console.error('Error loading entries:', e);
    } finally {
      loading = false;
    }
  }

  function formatDate(dateStr: string): string {
    return new Date(dateStr).toLocaleDateString('en-US', {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit'
    });
  }

  function nextPage() {
    currentPage++;
    loadEntries();
  }

  function prevPage() {
    if (currentPage > 0) {
      currentPage--;
      loadEntries();
    }
  }

  function toggleArchived() {
    includeArchived = !includeArchived;
    currentPage = 0;
    loadEntries();
  }

  function handleEntryClick(entry: Entry) {
    if (bulkActionMode) {
      toggleEntrySelection(entry.id);
    } else {
      dispatch('entrySelected', entry);
    }
  }

  // Drag and drop handlers
  function handleDragStart(event: DragEvent, entry: Entry) {
    event.dataTransfer?.setData('text/entry-id', entry.id);
    event.dataTransfer!.effectAllowed = 'move';
    
    // Add visual feedback to the dragged element
    const target = event.currentTarget as HTMLElement;
    target.classList.add('dragging');
  }

  function handleDragEnd(event: DragEvent) {
    // Remove visual feedback
    const target = event.currentTarget as HTMLElement;
    target.classList.remove('dragging');
  }

  // Bulk operations
  function toggleBulkMode() {
    bulkActionMode = !bulkActionMode;
    if (!bulkActionMode) {
      selectedEntries.clear();
      selectedEntries = selectedEntries; // Trigger reactivity
    }
  }

  function toggleEntrySelection(entryId: string) {
    if (selectedEntries.has(entryId)) {
      selectedEntries.delete(entryId);
    } else {
      selectedEntries.add(entryId);
    }
    selectedEntries = selectedEntries; // Trigger reactivity
  }

  function selectAllEntries() {
    entries.forEach(entry => selectedEntries.add(entry.id));
    selectedEntries = selectedEntries; // Trigger reactivity
  }

  function clearSelection() {
    selectedEntries.clear();
    selectedEntries = selectedEntries; // Trigger reactivity
  }

  async function moveSelectedToFolder(targetFolderId: string | null) {
    if (selectedEntries.size === 0) return;

    try {
      // Move each selected entry
      const promises = Array.from(selectedEntries).map(entryId =>
        invoke('move_entry_to_folder', { entryId, folderId: targetFolderId })
      );
      
      await Promise.all(promises);
      
      // Clear selection and reload entries
      clearSelection();
      await loadEntries();
      
      dispatch('entriesMoved', { 
        entryIds: Array.from(selectedEntries), 
        folderId: targetFolderId 
      });
      
    } catch (error) {
      console.error('Failed to move entries:', error);
      error = `Failed to move entries: ${error}`;
    }
  }

  async function toggleFavorite(entry: Entry, event: Event) {
    event.stopPropagation(); // Prevent triggering entry click
    
    try {
      await invoke('toggle_entry_favorite', { entryId: entry.id });
      // Update the local entry
      entry.is_favorite = !entry.is_favorite;
      entries = entries; // Trigger reactivity
    } catch (e) {
      console.error('Failed to toggle favorite:', e);
      error = `Failed to toggle favorite: ${e}`;
    }
  }

  onMount(() => {
    loadEntries();
  });
</script>

<div class="entry-list">
  <div class="header">
    <h2>Entries</h2>
    <div class="controls">
      <button 
        class="bulk-toggle-btn"
        class:active={bulkActionMode}
        on:click={toggleBulkMode}
        type="button"
      >
        {bulkActionMode ? 'Exit Bulk' : 'Bulk Select'}
      </button>
      
      <label>
        <input type="checkbox" bind:checked={includeArchived} on:change={toggleArchived} />
        Include archived
      </label>
    </div>
  </div>

  <!-- Bulk actions toolbar -->
  {#if bulkActionMode && selectedEntries.size > 0}
    <div class="bulk-actions">
      <div class="bulk-info">
        {selectedEntries.size} {selectedEntries.size === 1 ? 'entry' : 'entries'} selected
      </div>
      
      <div class="bulk-buttons">
        <button class="clear-btn" on:click={clearSelection}>
          Clear Selection
        </button>
        
        <button class="move-btn" on:click={() => moveSelectedToFolder(null)}>
          Move to Root
        </button>
        
        <!-- TODO: Add folder selection dropdown for moving -->
      </div>
    </div>
  {/if}

  <!-- Bulk selection controls -->
  {#if bulkActionMode}
    <div class="bulk-controls">
      <button class="select-all-btn" on:click={selectAllEntries}>
        Select All
      </button>
      <button class="clear-all-btn" on:click={clearSelection}>
        Clear All
      </button>
    </div>
  {/if}

  {#if error}
    <div class="error">
      {error}
    </div>
  {/if}

  {#if loading}
    <div class="loading">
      Loading entries...
    </div>
  {:else if entries.length === 0}
    <div class="empty">
      <p>No entries found.</p>
      <p>Create your first entry to get started!</p>
    </div>
  {:else}
    <div class="entries">
      {#each entries as entry (entry.id)}
        <div 
          class="entry-card" 
          class:archived={entry.is_archived}
          class:selected={selectedEntries.has(entry.id)}
          class:bulk-mode={bulkActionMode}
          draggable={!bulkActionMode}
          on:dragstart={(e) => !bulkActionMode && handleDragStart(e, entry)}
          on:dragend={!bulkActionMode && handleDragEnd}
          on:click={() => handleEntryClick(entry)} 
          on:keydown={(e) => e.key === 'Enter' && handleEntryClick(entry)} 
          role="button" 
          tabindex="0"
        >
          <div class="entry-header">
            <div class="entry-title-row">
              {#if bulkActionMode}
                <div class="entry-checkbox">
                  <input
                    type="checkbox"
                    checked={selectedEntries.has(entry.id)}
                    on:click|stopPropagation
                    on:change={() => toggleEntrySelection(entry.id)}
                    aria-label="Select {entry.title}"
                  />
                </div>
              {/if}
              
              <h3 class="entry-title">{entry.title}</h3>
              
              {#if !bulkActionMode}
                <button
                  class="favorite-btn"
                  class:favorite={entry.is_favorite}
                  on:click={(e) => toggleFavorite(entry, e)}
                  aria-label={entry.is_favorite ? 'Remove from favorites' : 'Add to favorites'}
                >
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <polygon points="12,2 15.09,8.26 22,9.27 17,14.14 18.18,21.02 12,17.77 5.82,21.02 7,14.14 2,9.27 8.91,8.26"/>
                  </svg>
                </button>
              {/if}
            </div>
            <div class="entry-meta">
              <span class="date">Updated: {formatDate(entry.updated_at)}</span>
              {#if entry.is_archived}
                <span class="archived-badge">Archived</span>
              {/if}
            </div>
          </div>
          
          <div class="entry-stats">
            {#if entry.word_count}
              <span class="stat">Words: {entry.word_count}</span>
            {/if}
            {#if entry.character_count}
              <span class="stat">Characters: {entry.character_count}</span>
            {/if}
          </div>
        </div>
      {/each}
    </div>

    <div class="pagination">
      <button on:click={prevPage} disabled={currentPage === 0}>
        Previous
      </button>
      <span class="page-info">Page {currentPage + 1}</span>
      <button on:click={nextPage} disabled={entries.length < pageSize}>
        Next
      </button>
    </div>
  {/if}
</div>

<style>
  .entry-list {
    @apply w-full;
  }

  .header {
    @apply flex justify-between items-center mb-6 pb-4;
    @apply border-b border-surface-200 dark:border-surface-700;
  }

  .header h2 {
    @apply text-2xl font-bold text-surface-900 dark:text-surface-50 m-0;
  }

  .controls {
    @apply flex gap-4 items-center;
  }

  .controls label {
    @apply flex items-center gap-2 text-surface-600 dark:text-surface-400 cursor-pointer;
    @apply text-sm font-medium;
  }

  .error {
    @apply bg-red-50 dark:bg-red-950/20 text-red-700 dark:text-red-400;
    @apply p-4 rounded-lg border border-red-200 dark:border-red-800 mb-4;
  }

  .loading {
    @apply text-center py-8 text-surface-600 dark:text-surface-400 text-lg;
  }

  .empty {
    @apply text-center py-12 text-surface-600 dark:text-surface-400;
  }

  .empty p:first-child {
    @apply text-xl font-medium mb-2;
  }

  .entries {
    @apply grid gap-4 grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4;
  }

  .entry-card {
    @apply bg-white dark:bg-surface-800 border border-surface-200 dark:border-surface-700 rounded-lg shadow-sm p-6 cursor-pointer transition-all duration-200;
    @apply hover:shadow-md hover:border-surface-300 dark:hover:border-surface-600;
  }

  .entry-card.archived {
    @apply opacity-70 bg-surface-50 dark:bg-surface-800/50;
  }

  .entry-header {
    @apply mb-4;
  }

  .entry-title-row {
    @apply flex items-start justify-between mb-2;
  }

  .entry-title {
    @apply text-surface-900 dark:text-surface-50 text-xl font-semibold;
    @apply m-0 leading-tight flex-1 mr-2;
  }

  .favorite-btn {
    @apply p-1 rounded-full transition-all duration-200 flex-shrink-0;
    @apply text-surface-400 dark:text-surface-500 hover:text-amber-500 hover:bg-amber-50 dark:hover:bg-amber-950/20;
    @apply border-none bg-transparent cursor-pointer;
  }

  .favorite-btn.favorite {
    @apply text-amber-500 bg-amber-50 dark:bg-amber-950/20;
  }

  .favorite-btn.favorite svg {
    @apply fill-current;
  }

  .favorite-btn:hover {
    @apply scale-110;
  }

  .entry-meta {
    @apply flex justify-between items-center flex-wrap gap-2;
  }

  .date {
    @apply text-surface-500 dark:text-surface-400 text-sm;
  }

  .archived-badge {
    @apply bg-amber-500 text-white px-2 py-1 rounded text-xs font-medium;
  }

  .entry-stats {
    @apply flex gap-4 text-surface-400 dark:text-surface-500 text-sm;
  }

  .stat {
    @apply flex items-center;
  }

  .pagination {
    @apply flex justify-center items-center gap-4 mt-8 pt-4;
    @apply border-t border-surface-200 dark:border-surface-700;
  }

  .pagination button {
    @apply bg-primary-500 hover:bg-primary-600 text-white disabled:bg-primary-300 disabled:cursor-not-allowed px-4 py-2 rounded-lg text-sm transition-colors duration-200;
  }

  .page-info {
    @apply text-surface-600 dark:text-surface-400 text-sm font-medium;
  }

  /* Drag and drop styles */
  .entry-card.dragging {
    @apply opacity-50 transform rotate-1 scale-95;
    @apply shadow-lg border-primary-300 dark:border-primary-700;
  }

  .entry-card[draggable="true"] {
    @apply cursor-grab;
  }

  .entry-card[draggable="true"]:active {
    @apply cursor-grabbing;
  }

  /* Bulk operations styles */
  .bulk-toggle-btn {
    @apply px-3 py-1 rounded-md text-sm font-medium;
    @apply bg-surface-100 dark:bg-surface-700;
    @apply text-surface-700 dark:text-surface-300;
    @apply hover:bg-surface-200 dark:hover:bg-surface-600;
    @apply transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }

  .bulk-toggle-btn.active {
    @apply bg-primary-100 dark:bg-primary-900/30;
    @apply text-primary-700 dark:text-primary-300;
    @apply border border-primary-300 dark:border-primary-700;
  }

  .bulk-actions {
    @apply flex items-center justify-between;
    @apply bg-primary-50 dark:bg-primary-950/20;
    @apply border border-primary-200 dark:border-primary-800;
    @apply rounded-lg p-3 mb-4;
  }

  .bulk-info {
    @apply text-primary-700 dark:text-primary-300;
    @apply font-medium text-sm;
  }

  .bulk-buttons {
    @apply flex gap-2;
  }

  .bulk-buttons button {
    @apply px-3 py-1 rounded-md text-sm font-medium;
    @apply transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }

  .clear-btn {
    @apply bg-surface-100 dark:bg-surface-700;
    @apply text-surface-700 dark:text-surface-300;
    @apply hover:bg-surface-200 dark:hover:bg-surface-600;
  }

  .move-btn {
    @apply bg-primary-600 hover:bg-primary-700;
    @apply text-white;
  }

  .bulk-controls {
    @apply flex gap-2 mb-4;
  }

  .select-all-btn,
  .clear-all-btn {
    @apply px-3 py-1 rounded-md text-sm;
    @apply bg-surface-100 dark:bg-surface-700;
    @apply text-surface-700 dark:text-surface-300;
    @apply hover:bg-surface-200 dark:hover:bg-surface-600;
    @apply transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-surface-500/20;
  }

  .entry-card.bulk-mode {
    @apply cursor-pointer;
  }

  .entry-card.selected {
    @apply bg-primary-50 dark:bg-primary-950/30;
    @apply border-primary-300 dark:border-primary-700;
    @apply ring-2 ring-primary-200 dark:ring-primary-800;
  }

  .entry-checkbox {
    @apply mr-3 flex-shrink-0;
  }

  .entry-checkbox input[type="checkbox"] {
    @apply w-4 h-4 rounded;
    @apply text-primary-600 bg-white dark:bg-surface-700;
    @apply border-surface-300 dark:border-surface-600;
    @apply focus:ring-primary-500/20 focus:ring-2;
  }
</style>