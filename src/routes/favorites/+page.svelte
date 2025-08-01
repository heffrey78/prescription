<script lang="ts">
  import FavoritesList from '$lib/components/FavoritesList.svelte';
  import EntryEditor from '$lib/components/EntryEditor.svelte';
  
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

  let selectedEntry: Entry | null = null;

  function handleEntrySelected(event: CustomEvent<Entry>) {
    selectedEntry = event.detail;
  }

  function handleBackToList() {
    selectedEntry = null;
  }
</script>

<svelte:head>
  <title>Favorites - Prescription</title>
  <meta name="description" content="Your favorite entries for quick access" />
</svelte:head>

<div class="favorites-page">
  {#if selectedEntry}
    <div class="entry-view">
      <div class="entry-header">
        <button class="back-button" on:click={handleBackToList}>
          ← Back to Favorites
        </button>
        <h1 class="entry-title">{selectedEntry.title}</h1>
        <div class="entry-meta">
          <span class="favorite-badge">⭐ Favorite</span>
          <span class="date">Updated: {new Date(selectedEntry.updated_at).toLocaleDateString()}</span>
        </div>
      </div>
      <EntryEditor 
        entry={selectedEntry} 
        on:entrySaved={handleBackToList}
      />
    </div>
  {:else}
    <FavoritesList on:entrySelected={handleEntrySelected} />
  {/if}
</div>

<style>
  .favorites-page {
    @apply w-full h-full;
  }

  .entry-view {
    @apply w-full h-full flex flex-col;
  }

  .entry-header {
    @apply mb-6 pb-4 border-b border-surface-200 dark:border-surface-700;
  }

  .back-button {
    @apply inline-flex items-center gap-2 text-primary-600 dark:text-primary-400;
    @apply hover:text-primary-700 dark:hover:text-primary-300;
    @apply text-sm font-medium mb-4 transition-colors duration-200;
    @apply bg-transparent border-none cursor-pointer;
  }

  .back-button:hover {
    @apply underline;
  }

  .entry-title {
    @apply text-3xl font-bold text-surface-900 dark:text-surface-50 mb-2 m-0;
  }

  .entry-meta {
    @apply flex items-center gap-4 text-sm;
  }

  .favorite-badge {
    @apply bg-amber-100 dark:bg-amber-950/30 text-amber-700 dark:text-amber-300;
    @apply px-3 py-1 rounded-full font-medium;
  }

  .date {
    @apply text-surface-600 dark:text-surface-400;
  }
</style>