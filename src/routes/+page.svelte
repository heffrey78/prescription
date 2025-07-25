<script lang="ts">
  import EntryList from '$lib/components/EntryList.svelte';
  import EntryEditor from '$lib/components/EntryEditor.svelte';
  import TagManager from '$lib/components/TagManager.svelte';
  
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

  let showEntryEditor = false;
  let showTagManager = false;
  let currentEntry: Entry | null = null;
  let entryListKey = 0; // Force re-render of entry list

  function openNewEntry() {
    currentEntry = null;
    showEntryEditor = true;
  }

  function openTagManager() {
    showTagManager = true;
  }

  function handleEntrySaved() {
    showEntryEditor = false;
    currentEntry = null;
    entryListKey++; // Refresh entry list
  }

  function handleEntryDeleted() {
    showEntryEditor = false;
    currentEntry = null;
    entryListKey++; // Refresh entry list
  }

  function closeEditors() {
    showEntryEditor = false;
    showTagManager = false;
    currentEntry = null;
  }
</script>

<div class="page-header">
  <h1 class="page-title">Entries</h1>
  <p class="page-subtitle">Manage your personal knowledge and journal entries</p>
  
  <div class="actions">
    <button class="primary-button" on:click={openNewEntry}>
      + New Entry
    </button>
    <button class="secondary-button" on:click={openTagManager}>
      Manage Tags
    </button>
  </div>
</div>

<div class="entries-section">
  {#key entryListKey}
    <EntryList />
  {/key}
</div>

<EntryEditor
  bind:visible={showEntryEditor}
  entry={currentEntry}
  on:close={closeEditors}
  on:saved={handleEntrySaved}
  on:deleted={handleEntryDeleted}
/>

<TagManager
  bind:visible={showTagManager}
  entryId={null}
  on:close={closeEditors}
/>

<style>
  .page-header {
    @apply mb-8;
  }

  .page-title {
    @apply text-3xl font-bold text-surface-900 dark:text-surface-50 mb-2;
  }

  .page-subtitle {
    @apply text-surface-600 dark:text-surface-400 text-lg mb-6;
  }

  .actions {
    @apply flex gap-4 flex-wrap;
  }

  .primary-button {
    @apply bg-primary-600 hover:bg-primary-700 text-white border-transparent;
    @apply focus:ring-primary-500/20 disabled:bg-surface-300 disabled:text-surface-500;
    @apply px-6 py-3 rounded-lg text-base font-semibold;
    @apply transition-colors duration-200;
  }

  .secondary-button {
    @apply bg-white dark:bg-surface-700 text-surface-900 dark:text-surface-100;
    @apply border-surface-300 dark:border-surface-600 hover:bg-surface-50 dark:hover:bg-surface-600;
    @apply focus:ring-primary-500/20;
    @apply px-6 py-3 rounded-lg text-base font-semibold;
    @apply transition-colors duration-200;
  }
</style>
