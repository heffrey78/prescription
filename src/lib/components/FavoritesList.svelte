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

  const dispatch = createEventDispatcher();

  let entries: Entry[] = [];
  let loading = false;
  let error = '';
  let currentPage = 0;
  let pageSize = 20;
  let totalCount = 0;

  async function loadFavorites() {
    loading = true;
    error = '';
    
    try {
      const [favEntries, count] = await Promise.all([
        invoke<Entry[]>('get_favorite_entries', {
          limit: pageSize,
          offset: currentPage * pageSize
        }),
        invoke<number>('get_favorites_count')
      ]);
      
      entries = favEntries;
      totalCount = count;
    } catch (e) {
      error = `Failed to load favorites: ${e}`;
      console.error('Error loading favorites:', e);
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
    if ((currentPage + 1) * pageSize < totalCount) {
      currentPage++;
      loadFavorites();
    }
  }

  function prevPage() {
    if (currentPage > 0) {
      currentPage--;
      loadFavorites();
    }
  }

  function handleEntryClick(entry: Entry) {
    dispatch('entrySelected', entry);
  }

  async function toggleFavorite(entry: Entry, event: Event) {
    event.stopPropagation(); // Prevent triggering entry click
    
    try {
      await invoke('toggle_entry_favorite', { entryId: entry.id });
      // Remove from favorites list since we toggled it off
      entries = entries.filter(e => e.id !== entry.id);
      totalCount--;
    } catch (e) {
      console.error('Failed to toggle favorite:', e);
      error = `Failed to toggle favorite: ${e}`;
    }
  }

  onMount(() => {
    loadFavorites();
  });
</script>

<div class="favorites-list">
  <div class="header">
    <h2>Favorite Entries</h2>
    <div class="stats">
      <span class="count">{totalCount} favorite{totalCount !== 1 ? 's' : ''}</span>
    </div>
  </div>

  {#if error}
    <div class="error">
      {error}
    </div>
  {/if}

  {#if loading}
    <div class="loading">
      Loading favorites...
    </div>
  {:else if entries.length === 0}
    <div class="empty">
      <div class="empty-icon">
        <svg width="64" height="64" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
          <polygon points="12,2 15.09,8.26 22,9.27 17,14.14 18.18,21.02 12,17.77 5.82,21.02 7,14.14 2,9.27 8.91,8.26"/>
        </svg>
      </div>
      <p>No favorite entries yet.</p>
      <p>Star entries to add them to your favorites!</p>
    </div>
  {:else}
    <div class="entries">
      {#each entries as entry (entry.id)}
        <div class="entry-card" on:click={() => handleEntryClick(entry)} on:keydown={(e) => e.key === 'Enter' && handleEntryClick(entry)} role="button" tabindex="0">
          <div class="entry-header">
            <div class="entry-title-row">
              <h3 class="entry-title">{entry.title}</h3>
              <button
                class="favorite-btn favorite"
                on:click={(e) => toggleFavorite(entry, e)}
                aria-label="Remove from favorites"
              >
                <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="2">
                  <polygon points="12,2 15.09,8.26 22,9.27 17,14.14 18.18,21.02 12,17.77 5.82,21.02 7,14.14 2,9.27 8.91,8.26"/>
                </svg>
              </button>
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

    {#if totalCount > pageSize}
      <div class="pagination">
        <button on:click={prevPage} disabled={currentPage === 0}>
          Previous
        </button>
        <span class="page-info">
          Page {currentPage + 1} of {Math.ceil(totalCount / pageSize)}
        </span>
        <button on:click={nextPage} disabled={(currentPage + 1) * pageSize >= totalCount}>
          Next
        </button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .favorites-list {
    @apply w-full;
  }

  .header {
    @apply flex justify-between items-center mb-6 pb-4;
    @apply border-b border-surface-200 dark:border-surface-700;
  }

  .header h2 {
    @apply text-2xl font-bold text-surface-900 dark:text-surface-50 m-0;
  }

  .stats {
    @apply flex gap-4 items-center;
  }

  .count {
    @apply text-surface-600 dark:text-surface-400 text-sm font-medium;
    @apply bg-amber-50 dark:bg-amber-950/20 text-amber-700 dark:text-amber-300;
    @apply px-3 py-1 rounded-full;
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

  .empty-icon {
    @apply flex justify-center mb-4 text-surface-300 dark:text-surface-600;
  }

  .empty p:first-of-type {
    @apply text-xl font-medium mb-2;
  }

  .entries {
    @apply grid gap-4 grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4;
  }

  .entry-card {
    @apply bg-white dark:bg-surface-800 border border-surface-200 dark:border-surface-700 rounded-lg shadow-sm p-6 cursor-pointer transition-all duration-200;
    @apply hover:shadow-md hover:border-surface-300 dark:hover:border-surface-600;
    @apply border-l-4 border-l-amber-500;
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
    @apply text-amber-500 bg-amber-50 dark:bg-amber-950/20;
    @apply border-none cursor-pointer;
  }

  .favorite-btn:hover {
    @apply scale-110 bg-amber-100 dark:bg-amber-950/30;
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
</style>