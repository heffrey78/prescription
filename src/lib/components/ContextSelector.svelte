<script lang="ts">
  import { createEventDispatcher, onMount } from 'svelte';
  import { fade, slide } from 'svelte/transition';
  import { invoke } from '@tauri-apps/api/core';
  
  export let selectedContext: string[] = [];
  
  const dispatch = createEventDispatcher<{
    select: string[];
    close: void;
  }>();
  
  interface JournalEntry {
    id: string;
    title: string;
    content: string;
    created_at: string;
    updated_at: string;
    tags: string[];
  }
  
  let availableEntries: JournalEntry[] = [];
  let loading = true;
  let error: string | null = null;
  let searchQuery = '';
  let localSelectedContext = [...selectedContext];
  
  // Filter entries based on search
  $: filteredEntries = availableEntries.filter(entry => {
    if (!searchQuery.trim()) return true;
    const query = searchQuery.toLowerCase();
    return (
      entry.title.toLowerCase().includes(query) ||
      entry.content.toLowerCase().includes(query) ||
      entry.tags.some(tag => tag.toLowerCase().includes(query))
    );
  });
  
  async function loadEntries() {
    try {
      loading = true;
      error = null;
      
      // Call Tauri command to get recent entries
      // For now, we'll create mock data since the command might not exist yet
      const entries = await invoke('get_recent_entries', { limit: 50 }).catch(() => {
        // Fallback mock data
        return [
          {
            id: '1',
            title: 'Morning Reflections',
            content: 'Today I woke up feeling grateful for the simple things in life...',
            created_at: new Date(Date.now() - 86400000).toISOString(),
            updated_at: new Date(Date.now() - 86400000).toISOString(),
            tags: ['gratitude', 'morning']
          },
          {
            id: '2', 
            title: 'Project Ideas',
            content: 'I have been thinking about starting a new coding project...',
            created_at: new Date(Date.now() - 172800000).toISOString(),
            updated_at: new Date(Date.now() - 172800000).toISOString(),
            tags: ['projects', 'coding']
          },
          {
            id: '3',
            title: 'Weekend Plans',
            content: 'This weekend I want to spend time outdoors and connect with nature...',
            created_at: new Date(Date.now() - 259200000).toISOString(),
            updated_at: new Date(Date.now() - 259200000).toISOString(),
            tags: ['weekend', 'nature']
          }
        ];
      });
      
      availableEntries = entries;
    } catch (e) {
      console.error('Failed to load entries:', e);
      error = `Failed to load entries: ${e}`;
    } finally {
      loading = false;
    }
  }
  
  function toggleEntry(entryId: string) {
    if (localSelectedContext.includes(entryId)) {
      localSelectedContext = localSelectedContext.filter(id => id !== entryId);
    } else {
      localSelectedContext = [...localSelectedContext, entryId];
    }
  }
  
  function applySelection() {
    dispatch('select', localSelectedContext);
    closeSelector();
  }
  
  function closeSelector() {
    dispatch('close');
  }
  
  function clearSelection() {
    localSelectedContext = [];
  }
  
  function selectAll() {
    localSelectedContext = filteredEntries.map(entry => entry.id);
  }
  
  function formatDate(dateString: string): string {
    try {
      const date = new Date(dateString);
      const now = new Date();
      const diffMs = now.getTime() - date.getTime();
      const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));
      
      if (diffDays === 0) return 'Today';
      if (diffDays === 1) return 'Yesterday';
      if (diffDays < 7) return `${diffDays} days ago`;
      if (diffDays < 30) return `${Math.floor(diffDays / 7)} weeks ago`;
      return date.toLocaleDateString();
    } catch {
      return 'Unknown date';
    }
  }
  
  function truncateContent(content: string, maxLength: number = 100): string {
    if (content.length <= maxLength) return content;
    return content.slice(0, maxLength) + '...';
  }
  
  onMount(() => {
    loadEntries();
  });
</script>

<!-- Backdrop -->
<div 
  class="selector-backdrop"
  transition:fade={{ duration: 200 }}
  on:click={closeSelector}
  on:keydown={(e) => e.key === 'Escape' && closeSelector()}
  role="button"
  tabindex="-1"
>
  <!-- Selector Panel -->
  <div 
    class="selector-panel"
    transition:slide={{ duration: 300 }}
    on:click|stopPropagation
    on:keydown={(e) => e.key === 'Escape' && closeSelector()}
    role="dialog"
    aria-labelledby="context-selector-title"
    tabindex="0"
  >
    <!-- Header -->
    <div class="selector-header">
      <h3 id="context-selector-title" class="selector-title">
        Add Context from Entries
      </h3>
      <button
        class="close-button"
        on:click={closeSelector}
        title="Close"
      >
        ✕
      </button>
    </div>
    
    <!-- Search -->
    <div class="search-section">
      <div class="search-container">
        <input
          type="text"
          bind:value={searchQuery}
          placeholder="Search entries..."
          class="search-input"
        />
        <div class="search-icon">🔍</div>
      </div>
    </div>
    
    <!-- Selection Controls -->
    <div class="controls-section">
      <div class="selection-info">
        <span class="selection-count">
          {localSelectedContext.length} selected
        </span>
      </div>
      
      <div class="selection-actions">
        <button
          class="control-btn"
          on:click={clearSelection}
          disabled={localSelectedContext.length === 0}
        >
          Clear All
        </button>
        <button
          class="control-btn"
          on:click={selectAll}
          disabled={filteredEntries.length === 0}
        >
          Select All
        </button>
      </div>
    </div>
    
    <!-- Content -->
    <div class="selector-content">
      {#if loading}
        <div class="loading-state">
          <div class="loading-spinner"></div>
          <p class="loading-text">Loading entries...</p>
        </div>
      {:else if error}
        <div class="error-state">
          <div class="error-icon">⚠️</div>
          <p class="error-text">{error}</p>
          <button class="retry-button" on:click={loadEntries}>
            Try Again
          </button>
        </div>
      {:else if filteredEntries.length === 0}
        <div class="empty-state">
          <div class="empty-icon">📝</div>
          <p class="empty-text">
            {searchQuery ? 'No entries match your search' : 'No entries available'}
          </p>
          {#if searchQuery}
            <button class="clear-search-button" on:click={() => searchQuery = ''}>
              Clear Search
            </button>
          {/if}
        </div>
      {:else}
        <div class="entries-list">
          {#each filteredEntries as entry (entry.id)}
            <button
              class="entry-item"
              class:selected={localSelectedContext.includes(entry.id)}
              on:click={() => toggleEntry(entry.id)}
            >
              <div class="entry-checkbox">
                {#if localSelectedContext.includes(entry.id)}
                  <div class="checkbox-checked">✓</div>
                {:else}
                  <div class="checkbox-unchecked"></div>
                {/if}
              </div>
              
              <div class="entry-content">
                <div class="entry-header">
                  <h4 class="entry-title">{entry.title}</h4>
                  <span class="entry-date">{formatDate(entry.created_at)}</span>
                </div>
                
                <p class="entry-preview">
                  {truncateContent(entry.content)}
                </p>
                
                {#if entry.tags.length > 0}
                  <div class="entry-tags">
                    {#each entry.tags.slice(0, 3) as tag}
                      <span class="tag">{tag}</span>
                    {/each}
                    {#if entry.tags.length > 3}
                      <span class="tag-overflow">+{entry.tags.length - 3}</span>
                    {/if}
                  </div>
                {/if}
              </div>
            </button>
          {/each}
        </div>
      {/if}
    </div>
    
    <!-- Footer -->
    <div class="selector-footer">
      <button
        class="cancel-button"
        on:click={closeSelector}
      >
        Cancel
      </button>
      
      <button
        class="apply-button"
        on:click={applySelection}
        disabled={localSelectedContext.length === 0}
      >
        Add Context ({localSelectedContext.length})
      </button>
    </div>
  </div>
</div>

<style>
  .selector-backdrop {
    @apply fixed inset-0 z-50;
    @apply bg-black/20 dark:bg-black/40;
    @apply flex items-start justify-center;
    @apply p-4 pt-8;
  }
  
  .selector-panel {
    @apply bg-white dark:bg-surface-800;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-lg shadow-xl;
    @apply w-full max-w-2xl;
    @apply max-h-[85vh] flex flex-col;
  }
  
  /* Header */
  .selector-header {
    @apply flex items-center justify-between;
    @apply px-4 py-3;
    @apply border-b border-surface-200 dark:border-surface-700;
  }
  
  .selector-title {
    @apply text-lg font-semibold;
    @apply text-surface-900 dark:text-surface-50;
  }
  
  .close-button {
    @apply w-8 h-8 flex items-center justify-center;
    @apply text-surface-500 dark:text-surface-400;
    @apply hover:text-surface-700 dark:hover:text-surface-200;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply rounded-md transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  /* Search */
  .search-section {
    @apply px-4 py-3;
    @apply border-b border-surface-200 dark:border-surface-700;
  }
  
  .search-container {
    @apply relative;
  }
  
  .search-input {
    @apply w-full pl-4 pr-10 py-2;
    @apply bg-surface-50 dark:bg-surface-900;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-md;
    @apply text-surface-900 dark:text-surface-100;
    @apply placeholder-surface-500 dark:placeholder-surface-400;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
    @apply focus:border-primary-300 dark:focus:border-primary-700;
  }
  
  .search-icon {
    @apply absolute right-3 top-1/2 transform -translate-y-1/2;
    @apply text-surface-400 dark:text-surface-500;
    @apply pointer-events-none;
  }
  
  /* Controls */
  .controls-section {
    @apply flex items-center justify-between;
    @apply px-4 py-2;
    @apply bg-surface-50 dark:bg-surface-800/50;
    @apply border-b border-surface-200 dark:border-surface-700;
  }
  
  .selection-info {
    @apply text-sm text-surface-600 dark:text-surface-400;
  }
  
  .selection-count {
    @apply font-medium;
  }
  
  .selection-actions {
    @apply flex gap-2;
  }
  
  .control-btn {
    @apply px-3 py-1 text-sm;
    @apply text-surface-600 dark:text-surface-400;
    @apply hover:text-surface-900 dark:hover:text-surface-100;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply rounded transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  .control-btn:disabled {
    @apply opacity-50 cursor-not-allowed;
    @apply hover:text-surface-600 dark:hover:text-surface-400;
    @apply hover:bg-transparent;
  }
  
  /* Content */
  .selector-content {
    @apply flex-1 overflow-y-auto;
    @apply p-4;
  }
  
  /* Loading/Error/Empty States */
  .loading-state,
  .error-state,
  .empty-state {
    @apply text-center py-8;
  }
  
  .loading-spinner {
    @apply w-8 h-8 border-2 border-surface-200 dark:border-surface-700;
    @apply border-t-primary-500 rounded-full;
    @apply animate-spin mx-auto mb-3;
  }
  
  .loading-text,
  .error-text,
  .empty-text {
    @apply text-surface-600 dark:text-surface-400;
  }
  
  .error-icon,
  .empty-icon {
    @apply text-4xl mb-3;
  }
  
  .retry-button,
  .clear-search-button {
    @apply mt-3 px-4 py-2;
    @apply bg-primary-500 text-white;
    @apply hover:bg-primary-600;
    @apply rounded-md transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  /* Entries List */
  .entries-list {
    @apply space-y-2;
  }
  
  .entry-item {
    @apply w-full flex items-start gap-3;
    @apply p-3 rounded-lg;
    @apply text-left;
    @apply bg-surface-50 dark:bg-surface-900;
    @apply hover:bg-surface-100 dark:hover:bg-surface-800;
    @apply border border-transparent;
    @apply transition-all duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  .entry-item.selected {
    @apply bg-primary-50 dark:bg-primary-950/30;
    @apply border-primary-200 dark:border-primary-800;
  }
  
  .entry-checkbox {
    @apply flex-shrink-0 mt-1;
  }
  
  .checkbox-checked {
    @apply w-5 h-5 flex items-center justify-center;
    @apply bg-primary-500 text-white;
    @apply rounded border-2 border-primary-500;
    @apply text-sm;
  }
  
  .checkbox-unchecked {
    @apply w-5 h-5;
    @apply border-2 border-surface-300 dark:border-surface-600;
    @apply rounded;
  }
  
  .entry-content {
    @apply flex-1 min-w-0;
  }
  
  .entry-header {
    @apply flex items-start justify-between gap-2 mb-2;
  }
  
  .entry-title {
    @apply font-medium;
    @apply text-surface-900 dark:text-surface-100;
    @apply truncate;
  }
  
  .entry-date {
    @apply text-xs text-surface-500 dark:text-surface-400;
    @apply flex-shrink-0;
  }
  
  .entry-preview {
    @apply text-sm text-surface-600 dark:text-surface-400;
    @apply leading-relaxed mb-2;
  }
  
  .entry-tags {
    @apply flex items-center gap-1 flex-wrap;
  }
  
  .tag {
    @apply px-2 py-1 text-xs;
    @apply bg-surface-200 dark:bg-surface-700;
    @apply text-surface-700 dark:text-surface-300;
    @apply rounded-full;
  }
  
  .tag-overflow {
    @apply px-2 py-1 text-xs;
    @apply text-surface-500 dark:text-surface-400;
    @apply font-medium;
  }
  
  /* Footer */
  .selector-footer {
    @apply flex items-center justify-end gap-3;
    @apply px-4 py-3;
    @apply border-t border-surface-200 dark:border-surface-700;
    @apply bg-surface-50 dark:bg-surface-800/50;
  }
  
  .cancel-button {
    @apply px-4 py-2;
    @apply text-surface-600 dark:text-surface-400;
    @apply hover:text-surface-900 dark:hover:text-surface-100;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply rounded-md transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  .apply-button {
    @apply px-4 py-2;
    @apply bg-primary-500 text-white;
    @apply hover:bg-primary-600;
    @apply rounded-md transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
    @apply disabled:opacity-50 disabled:cursor-not-allowed;
    @apply disabled:hover:bg-primary-500;
  }
  
  /* Mobile optimizations */
  @media (max-width: 640px) {
    .selector-backdrop {
      @apply p-2 pt-4;
    }
    
    .selector-panel {
      @apply max-h-[95vh];
    }
    
    .entry-item {
      @apply p-2;
    }
    
    .entry-header {
      @apply flex-col items-start gap-1;
    }
    
    .entry-date {
      @apply text-xs;
    }
  }
</style>