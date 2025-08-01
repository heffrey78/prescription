<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { selectedFolderId, FolderService } from '$lib/stores/folders';
  import type { Folder } from '$lib/types/folders';

  const dispatch = createEventDispatcher();

  let breadcrumbPath: (Folder | null)[] = [];
  let loading = false;

  // Reactive statement to build breadcrumb when selected folder changes
  $: if ($selectedFolderId !== undefined) {
    buildBreadcrumb($selectedFolderId);
  }

  async function buildBreadcrumb(folderId: string | null) {
    if (folderId === null) {
      breadcrumbPath = [null]; // Root path
      return;
    }

    loading = true;
    try {
      const path: (Folder | null)[] = [null]; // Start with root
      let currentFolderId: string | null = folderId;

      // Build path from current folder to root
      const visitedFolders = new Set<string>();
      
      while (currentFolderId) {
        // Prevent infinite loops
        if (visitedFolders.has(currentFolderId)) {
          console.warn('Circular folder reference detected');
          break;
        }
        visitedFolders.add(currentFolderId);

        const folders = await FolderService.getFolderTree();
        const folder = findFolderInTree(folders, currentFolderId);
        
        if (folder) {
          path.splice(-1, 0, folder); // Insert before the last element (root)
          currentFolderId = folder.parent_id;
        } else {
          break;
        }
      }

      breadcrumbPath = path;
    } catch (error) {
      console.error('Failed to build breadcrumb:', error);
      breadcrumbPath = [null]; // Fallback to root
    } finally {
      loading = false;
    }
  }

  function findFolderInTree(tree: any[], folderId: string): Folder | null {
    for (const node of tree) {
      if (node.folder.id === folderId) {
        return node.folder;
      }
      
      const found = findFolderInTree(node.children, folderId);
      if (found) return found;
    }
    return null;
  }

  function navigateToFolder(folder: Folder | null) {
    selectedFolderId.set(folder?.id || null);
    dispatch('folderSelected', { folderId: folder?.id || null });
  }
</script>

<nav class="breadcrumb" aria-label="Breadcrumb">
  {#if loading}
    <div class="breadcrumb-loading">
      <span class="loading-icon">⏳</span>
      Loading path...
    </div>
  {:else}
    <ol class="breadcrumb-list">
      {#each breadcrumbPath as folder, index}
        <li class="breadcrumb-item">
          {#if index > 0}
            <span class="breadcrumb-separator" aria-hidden="true">
              /
            </span>
          {/if}
          
          {#if index === breadcrumbPath.length - 1}
            <!-- Current folder (not clickable) -->
            <span class="breadcrumb-current" aria-current="page">
              {#if folder === null}
                <span class="breadcrumb-icon">🏠</span>
                All Entries
              {:else}
                <span class="breadcrumb-icon">📁</span>
                {folder.name}
              {/if}
            </span>
          {:else}
            <!-- Clickable folder -->
            <button
              class="breadcrumb-link"
              on:click={() => navigateToFolder(folder)}
              type="button"
            >
              {#if folder === null}
                <span class="breadcrumb-icon">🏠</span>
                All Entries
              {:else}
                <span class="breadcrumb-icon">📁</span>
                {folder.name}
              {/if}
            </button>
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
</nav>

<style>
  .breadcrumb {
    @apply bg-surface-50 dark:bg-surface-800/50;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-lg px-4 py-3 mb-4;
  }

  .breadcrumb-loading {
    @apply flex items-center gap-2;
    @apply text-surface-600 dark:text-surface-400;
    @apply text-sm;
  }

  .loading-icon {
    @apply animate-spin;
  }

  .breadcrumb-list {
    @apply flex items-center flex-wrap gap-1;
    @apply list-none m-0 p-0;
  }

  .breadcrumb-item {
    @apply flex items-center;
  }

  .breadcrumb-separator {
    @apply mx-2 text-surface-400 dark:text-surface-500;
    @apply text-sm;
  }

  .breadcrumb-link {
    @apply flex items-center gap-2;
    @apply text-surface-600 dark:text-surface-400;
    @apply hover:text-surface-900 dark:hover:text-surface-100;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply px-2 py-1 rounded-md;
    @apply transition-colors duration-200;
    @apply text-sm font-medium;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
    @apply max-w-xs truncate;
  }

  .breadcrumb-current {
    @apply flex items-center gap-2;
    @apply text-surface-900 dark:text-surface-100;
    @apply font-semibold;
    @apply text-sm;
    @apply max-w-xs truncate;
  }

  .breadcrumb-icon {
    @apply text-base flex-shrink-0;
  }

  /* Responsive design */
  @media (max-width: 640px) {
    .breadcrumb {
      @apply px-3 py-2;
    }
    
    .breadcrumb-link,
    .breadcrumb-current {
      @apply text-xs max-w-24;
    }
    
    .breadcrumb-separator {
      @apply mx-1 text-xs;
    }
  }
</style>