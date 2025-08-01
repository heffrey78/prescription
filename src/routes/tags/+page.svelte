<script lang="ts">
  // Tags functionality placeholder
</script>

<svelte:head>
  <title>Tags - Prescription</title>
  <meta name="description" content="Manage and organize your tags" />
</svelte:head>

<div class="tags-page">
  <div class="page-header">
    <h1 class="page-title">
      <span class="title-icon">🏷️</span>
      Tags
    </h1>
    <p class="page-description">
      Manage and organize your tags to better categorize your journal entries.
    </p>
  </div>
  
  <div class="tags-content">
    <div class="tags-placeholder">
      <p>Tag management functionality will be implemented here.</p>
    </div>
  </div>
</div>

<style>
  .tags-page {
    @apply flex flex-col h-full;
  }
  
  .page-header {
    @apply mb-8;
  }
  
  .page-title {
    @apply text-3xl font-bold flex items-center gap-3 mb-2;
    @apply text-surface-900 dark:text-surface-50;
  }
  
  .title-icon {
    @apply text-3xl;
  }
  
  .page-description {
    @apply text-surface-600 dark:text-surface-400 text-lg;
  }
  
  .tags-content {
    @apply flex-1;
  }
  
  .tags-placeholder {
    @apply bg-white dark:bg-surface-800 rounded-lg border border-surface-200 dark:border-surface-700;
    @apply p-8 text-center;
  }
  
  .tags-placeholder p {
    @apply text-surface-600 dark:text-surface-400;
  }
</style>