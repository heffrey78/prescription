<script lang="ts">
  import EntryList from '$lib/components/EntryList.svelte';
  import EntryEditor from '$lib/components/EntryEditor.svelte';
  import TagManager from '$lib/components/TagManager.svelte';
  import FolderTree from '$lib/components/FolderTree.svelte';
  import Breadcrumb from '$lib/components/Breadcrumb.svelte';
  import { selectedFolderId } from '$lib/stores/folders';
  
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
  let currentFolderId: string | null = null;

  // Subscribe to folder selection changes
  selectedFolderId.subscribe(folderId => {
    currentFolderId = folderId;
    entryListKey++; // Refresh entry list when folder changes
  });

  function openNewEntry() {
    console.log('openNewEntry called');
    currentEntry = null;
    showEntryEditor = true;
    console.log('showEntryEditor set to:', showEntryEditor);
  }

  function openEntry(entry: Entry) {
    console.log('openEntry called with:', entry);
    currentEntry = entry;
    showEntryEditor = true;
  }

  function openTagManager() {
    console.log('openTagManager called');
    showTagManager = true;
    console.log('showTagManager set to:', showTagManager);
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

  function handleFolderSelected(event: CustomEvent) {
    // The store update will trigger the subscription above
  }

  function handleEntryMoved(event: CustomEvent) {
    // Refresh the entry list when an entry is moved
    entryListKey++;
  }
</script>

<div class="page-header">
  <h1 class="page-title">Entries</h1>
  <p class="page-subtitle">Manage your personal knowledge and journal entries</p>
  
  <div class="actions">
    <button class="btn-primary" on:click={openNewEntry}>
      + New Entry
    </button>
    <button class="btn-secondary" on:click={openTagManager}>
      Manage Tags
    </button>
  </div>
</div>

<div class="content-layout">
  <!-- Sidebar with folder tree -->
  <aside class="sidebar">
    <FolderTree 
      on:folderSelected={handleFolderSelected} 
      on:entryMoved={handleEntryMoved}
    />
  </aside>
  
  <!-- Main content area -->
  <div class="main-content">
    <!-- Breadcrumb navigation -->
    <Breadcrumb on:folderSelected={handleFolderSelected} />
    
    <div class="entries-section">
      {#key entryListKey}
        <EntryList 
          folderId={currentFolderId}
          on:entrySelected={(e) => openEntry(e.detail)} 
        />
      {/key}
    </div>
  </div>
</div>

<EntryEditor
  bind:visible={showEntryEditor}
  entry={currentEntry}
  folderId={currentFolderId}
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

  .btn-primary {
    @apply bg-primary-600 hover:bg-primary-700 text-white border-transparent;
    @apply focus:ring-primary-500/20 disabled:bg-surface-300 disabled:text-surface-500;
    @apply px-6 py-3 rounded-lg text-base font-semibold;
    @apply transition-colors duration-200 border;
  }

  .btn-secondary {
    @apply bg-white dark:bg-surface-700 text-surface-900 dark:text-surface-100;
    @apply border-surface-300 dark:border-surface-600 hover:bg-surface-50 dark:hover:bg-surface-600;
    @apply focus:ring-primary-500/20;
    @apply px-6 py-3 rounded-lg text-base font-semibold;
    @apply transition-colors duration-200 border;
  }


  .content-layout {
    @apply grid grid-cols-[300px_1fr] gap-6;
    @apply h-full;
  }

  .sidebar {
    @apply min-h-0; /* Allow shrinking */
  }

  .main-content {
    @apply min-h-0 overflow-hidden;
  }

  .entries-section {
    @apply h-full;
  }

  /* Responsive design */
  @media (max-width: 1024px) {
    .content-layout {
      @apply grid-cols-[250px_1fr] gap-4;
    }
  }

  @media (max-width: 768px) {
    .content-layout {
      @apply grid-cols-1 gap-4;
    }
    
    .sidebar {
      @apply order-2;
    }
    
    .main-content {
      @apply order-1;
    }
  }
</style>
