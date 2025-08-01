<script lang="ts">
  // Search functionality placeholder
</script>

<svelte:head>
  <title>Search - Prescription</title>
  <meta name="description" content="Search through your journal entries and knowledge base" />
</svelte:head>

<div class="search-page">
  <div class="page-header">
    <h1 class="page-title">
      <span class="title-icon">🔍</span>
      Search
    </h1>
    <p class="page-description">
      Search through your journal entries and knowledge base with full-text and semantic search.
    </p>
  </div>
  
  <div class="search-content">
    <div class="search-placeholder">
      <p>Search functionality will be implemented here.</p>
    </div>
  </div>
</div>

<style>
  .search-page {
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
  
  .search-content {
    @apply flex-1;
  }
  
  .search-placeholder {
    @apply bg-white dark:bg-surface-800 rounded-lg border border-surface-200 dark:border-surface-700;
    @apply p-8 text-center;
  }
  
  .search-placeholder p {
    @apply text-surface-600 dark:text-surface-400;
  }
</style>