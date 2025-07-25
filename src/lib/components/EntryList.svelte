<script lang="ts">
  import { onMount } from 'svelte';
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
    archived: boolean;
  }

  let entries: Entry[] = [];
  let loading = false;
  let error = '';
  let currentPage = 0;
  let pageSize = 20;
  let includeArchived = false;

  async function loadEntries() {
    loading = true;
    error = '';
    
    try {
      entries = await invoke('list_entries', {
        limit: pageSize,
        offset: currentPage * pageSize,
        includeArchived
      });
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

  onMount(() => {
    loadEntries();
  });
</script>

<div class="entry-list">
  <div class="header">
    <h2>Entries</h2>
    <div class="controls">
      <label>
        <input type="checkbox" bind:checked={includeArchived} on:change={toggleArchived} />
        Include archived
      </label>
    </div>
  </div>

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
        <div class="entry-card" class:archived={entry.archived}>
          <div class="entry-header">
            <h3 class="entry-title">{entry.title}</h3>
            <div class="entry-meta">
              <span class="date">Updated: {formatDate(entry.updated_at)}</span>
              {#if entry.archived}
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
    @apply card p-6 cursor-pointer transition-all duration-200;
    @apply hover:shadow-md hover:border-surface-300 dark:hover:border-surface-600;
  }

  .entry-card.archived {
    @apply opacity-70 bg-surface-50 dark:bg-surface-800/50;
  }

  .entry-header {
    @apply mb-4;
  }

  .entry-title {
    @apply text-surface-900 dark:text-surface-50 text-xl font-semibold;
    @apply m-0 mb-2 leading-tight;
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
    @apply btn-primary px-4 py-2 rounded-lg text-sm transition-colors duration-200;
  }

  .page-info {
    @apply text-surface-600 dark:text-surface-400 text-sm font-medium;
  }
</style>