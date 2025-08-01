<script lang="ts">
  import { onMount, createEventDispatcher } from 'svelte';
  import { folderTree, selectedFolderId, FolderService } from '$lib/stores/folders';
  import type { FolderWithChildren, NewFolder } from '$lib/types/folders';

  const dispatch = createEventDispatcher();

  let showCreateDialog = false;
  let newFolderName = '';
  let newFolderParent: string | null = null;
  let expandedFolders = new Set<string>();

  onMount(() => {
    loadFolderTree();
  });

  async function loadFolderTree() {
    try {
      await FolderService.refreshFolderTree();
    } catch (error) {
      console.error('Failed to load folder tree:', error);
    }
  }

  function toggleFolder(folderId: string) {
    if (expandedFolders.has(folderId)) {
      expandedFolders.delete(folderId);
    } else {
      expandedFolders.add(folderId);
    }
    expandedFolders = new Set(expandedFolders); // Trigger reactivity
  }

  function selectFolder(folderId: string | null) {
    selectedFolderId.set(folderId);
    dispatch('folderSelected', { folderId });
  }

  function openCreateDialog(parentId: string | null = null) {
    newFolderParent = parentId;
    newFolderName = '';
    showCreateDialog = true;
  }

  async function createFolder() {
    if (!newFolderName.trim()) return;

    try {
      const newFolder: NewFolder = {
        name: newFolderName.trim(),
        parent_id: newFolderParent
      };
      
      await FolderService.createFolder(newFolder);
      await loadFolderTree();
      
      showCreateDialog = false;
      newFolderName = '';
      newFolderParent = null;
    } catch (error) {
      console.error('Failed to create folder:', error);
    }
  }

  // Render folder tree iteratively to prevent recursion
  function renderFolderTree(folders: FolderWithChildren[], depth = 0): any[] {
    const maxDepth = 10;
    if (depth > maxDepth) return [];
    
    const result = [];
    for (const folder of folders) {
      result.push({
        folder: folder.folder,
        depth,
        expanded: expandedFolders.has(folder.folder.id),
        selected: $selectedFolderId === folder.folder.id
      });
      
      if (expandedFolders.has(folder.folder.id) && folder.children.length > 0) {
        result.push(...renderFolderTree(folder.children, depth + 1));
      }
    }
    return result;
  }

  $: flatFolders = renderFolderTree($folderTree);

  // Drag and drop handlers
  function handleDragOver(event: DragEvent) {
    event.preventDefault();
    event.stopPropagation();
  }

  function handleDragLeave(event: DragEvent) {
    event.preventDefault();
    event.stopPropagation();
  }

  function handleDrop(event: DragEvent, folderId: string | null) {
    event.preventDefault();
    event.stopPropagation();
    
    const entryId = event.dataTransfer?.getData('text/plain');
    if (entryId) {
      dispatch('entryMoved', { entryId, folderId });
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      createFolder();
    } else if (event.key === 'Escape') {
      showCreateDialog = false;
    }
  }
</script>

<div class="folder-tree">
  <div class="folder-tree-header">
    <h3 class="folder-tree-title">Folders</h3>
    <button
      class="create-folder-btn"
      on:click={() => openCreateDialog()}
      title="Create new folder"
    >
      <span class="icon">📁</span>
      <span class="plus">+</span>
    </button>
  </div>

  <div class="folder-list">
    <!-- Root folder (All entries) -->
    <div 
      class="folder-item root-item drop-zone" 
      class:selected={$selectedFolderId === null}
      on:dragover={handleDragOver}
      on:dragleave={handleDragLeave}
      on:drop={(e) => handleDrop(e, null)}
    >
      <button
        class="folder-button"
        on:click={() => selectFolder(null)}
      >
        <span class="folder-icon">📂</span>
        <span class="folder-name">All Entries</span>
      </button>
    </div>

    <!-- Flat folder list to prevent recursion -->
    {#each flatFolders as item}
      <div 
        class="folder-item drop-zone" 
        class:selected={item.selected}
        style="padding-left: {item.depth * 20 + 16}px"
        on:dragover={handleDragOver}
        on:dragleave={handleDragLeave}
        on:drop={(e) => handleDrop(e, item.folder.id)}
      >
        <button
          class="folder-button"
          on:click={() => selectFolder(item.folder.id)}
        >
          {#if item.folder.children?.length > 0}
            <button
              class="expand-btn"
              on:click|stopPropagation={() => toggleFolder(item.folder.id)}
            >
              {item.expanded ? '▼' : '▶'}
            </button>
          {:else}
            <span class="expand-spacer"></span>
          {/if}
          
          <span class="folder-icon">📁</span>
          <span class="folder-name">{item.folder.name}</span>
        </button>
        
        <button
          class="add-subfolder-btn"
          on:click|stopPropagation={() => openCreateDialog(item.folder.id)}
          title="Add subfolder"
        >
          +
        </button>
      </div>
    {/each}
  </div>
</div>

<!-- Folder creation dialog -->
{#if showCreateDialog}
  <div class="dialog-overlay" on:click={() => showCreateDialog = false}>
    <div class="dialog" on:click={(e) => e.stopPropagation()}>
      <h4 class="dialog-title">Create New Folder</h4>
      <div class="dialog-content">
        <label class="input-label">
          Folder Name:
          <input
            type="text"
            bind:value={newFolderName}
            on:keydown={handleKeydown}
            autofocus
            class="folder-name-input"
          />
        </label>
      </div>
      <div class="dialog-actions">
        <button class="btn-secondary" on:click={() => showCreateDialog = false}>
          Cancel
        </button>
        <button 
          class="btn-primary" 
          on:click={createFolder}
          disabled={!newFolderName.trim()}
        >
          Create
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .folder-tree {
    @apply bg-white dark:bg-surface-800 rounded-lg border border-surface-200 dark:border-surface-700;
    @apply p-4 h-full flex flex-col;
  }

  .folder-tree-header {
    @apply flex items-center justify-between mb-4 pb-2 border-b border-surface-200 dark:border-surface-700;
  }

  .folder-tree-title {
    @apply text-lg font-semibold text-surface-900 dark:text-surface-50 m-0;
  }

  .create-folder-btn {
    @apply flex items-center gap-1 px-2 py-1 text-sm;
    @apply text-surface-600 dark:text-surface-400;
    @apply hover:text-surface-900 dark:hover:text-surface-100;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply rounded transition-colors duration-200;
    @apply bg-transparent border-none cursor-pointer;
  }

  .icon {
    @apply text-base;
  }

  .plus {
    @apply text-xs font-bold;
  }

  .folder-list {
    @apply flex-1 overflow-y-auto;
  }

  .folder-item {
    @apply flex items-center justify-between;
    @apply py-1 px-2 rounded;
    @apply hover:bg-surface-50 dark:hover:bg-surface-700;
    @apply transition-colors duration-200;
  }

  .folder-item.selected {
    @apply bg-primary-50 dark:bg-primary-950/20;
    @apply border-l-2 border-primary-500;
  }

  .folder-item.root-item {
    @apply font-medium;
  }

  .folder-button {
    @apply flex items-center gap-2 flex-1;
    @apply text-left text-surface-700 dark:text-surface-300;
    @apply hover:text-surface-900 dark:hover:text-surface-100;
    @apply bg-transparent border-none cursor-pointer;
    @apply transition-colors duration-200;
  }

  .expand-btn {
    @apply w-4 h-4 flex items-center justify-center;
    @apply text-xs text-surface-500 dark:text-surface-400;
    @apply hover:text-surface-700 dark:hover:text-surface-200;
    @apply bg-transparent border-none cursor-pointer;
  }

  .expand-spacer {
    @apply w-4 h-4;
  }

  .folder-icon {
    @apply text-base;
  }

  .folder-name {
    @apply flex-1 truncate;
  }

  .add-subfolder-btn {
    @apply w-6 h-6 flex items-center justify-center;
    @apply text-xs font-bold;
    @apply text-surface-400 dark:text-surface-500;
    @apply hover:text-surface-600 dark:hover:text-surface-300;
    @apply hover:bg-surface-100 dark:hover:bg-surface-600;
    @apply rounded transition-colors duration-200;
    @apply bg-transparent border-none cursor-pointer;
    @apply opacity-0 group-hover:opacity-100;
  }

  .folder-item:hover .add-subfolder-btn {
    @apply opacity-100;
  }

  .drop-zone.drag-over {
    @apply bg-primary-100 dark:bg-primary-900/20;
    @apply border-primary-300 dark:border-primary-600;
  }

  /* Dialog styles */
  .dialog-overlay {
    @apply fixed inset-0 bg-black/50 flex items-center justify-center z-50;
  }

  .dialog {
    @apply bg-white dark:bg-surface-800 rounded-lg shadow-xl;
    @apply border border-surface-200 dark:border-surface-700;
    @apply p-6 w-full max-w-md mx-4;
  }

  .dialog-title {
    @apply text-lg font-semibold text-surface-900 dark:text-surface-50;
    @apply mb-4 m-0;
  }

  .dialog-content {
    @apply mb-6;
  }

  .input-label {
    @apply block text-sm font-medium text-surface-700 dark:text-surface-300;
    @apply mb-2;
  }

  .folder-name-input {
    @apply w-full px-3 py-2 mt-1;
    @apply bg-white dark:bg-surface-700;
    @apply border border-surface-300 dark:border-surface-600;
    @apply text-surface-900 dark:text-surface-100;
    @apply rounded-md;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20 focus:border-primary-500;
  }

  .dialog-actions {
    @apply flex justify-end gap-3;
  }

  .btn-primary {
    @apply bg-primary-600 hover:bg-primary-700 text-white border-transparent;
    @apply focus:ring-primary-500/20 disabled:bg-surface-300 disabled:text-surface-500;
    @apply px-4 py-2 rounded-lg text-base font-semibold;
    @apply transition-colors duration-200 border;
  }

  .btn-secondary {
    @apply bg-white dark:bg-surface-700 text-surface-900 dark:text-surface-100;
    @apply border-surface-300 dark:border-surface-600 hover:bg-surface-50 dark:hover:bg-surface-600;
    @apply focus:ring-primary-500/20;
    @apply px-4 py-2 rounded-lg text-base font-semibold;
    @apply transition-colors duration-200 border;
  }
</style>