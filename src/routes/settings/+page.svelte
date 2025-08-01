<script lang="ts">
  // Settings functionality placeholder
</script>

<svelte:head>
  <title>Settings - Prescription</title>
  <meta name="description" content="Configure your application settings" />
</svelte:head>

<div class="settings-page">
  <div class="page-header">
    <h1 class="page-title">
      <span class="title-icon">⚙️</span>
      Settings
    </h1>
    <p class="page-description">
      Configure your application preferences, privacy settings, and more.
    </p>
  </div>
  
  <div class="settings-content">
    <div class="settings-placeholder">
      <p>Settings functionality will be implemented here.</p>
    </div>
  </div>
</div>

<style>
  .settings-page {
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
  
  .settings-content {
    @apply flex-1;
  }
  
  .settings-placeholder {
    @apply bg-white dark:bg-surface-800 rounded-lg border border-surface-200 dark:border-surface-700;
    @apply p-8 text-center;
  }
  
  .settings-placeholder p {
    @apply text-surface-600 dark:text-surface-400;
  }
</style>