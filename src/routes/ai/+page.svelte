<script lang="ts">
  import ChatInterface from '$lib/components/ChatInterface.svelte';
</script>

<svelte:head>
  <title>AI Chat - Prescription</title>
  <meta name="description" content="Chat with AI about your journal entries and get personalized insights" />
</svelte:head>

<div class="ai-chat-page">
  <div class="page-header">
    <div class="header-content">
      <div class="header-text">
        <h1 class="page-title">
          <span class="title-icon">🤖</span>
          AI Chat
        </h1>
        <p class="page-description">
          Chat with AI about your journal entries and get personalized insights. All processing happens locally for complete privacy.
        </p>
      </div>
    </div>
  </div>
  
  <div class="chat-container">
    <ChatInterface />
  </div>
</div>

<style>
  .ai-chat-page {
    @apply flex flex-col h-full;
  }
  
  .page-header {
    @apply bg-white dark:bg-surface-800;
    @apply border-b border-surface-200 dark:border-surface-700;
    @apply px-6 py-4;
  }
  
  .header-content {
    @apply max-w-4xl mx-auto;
  }
  
  .header-text {
    @apply space-y-2;
  }
  
  .page-title {
    @apply text-2xl font-bold flex items-center gap-3;
    @apply text-surface-900 dark:text-surface-50;
  }
  
  .title-icon {
    @apply text-2xl;
  }
  
  .page-description {
    @apply text-surface-600 dark:text-surface-400;
    @apply text-sm leading-relaxed;
  }
  
  .chat-container {
    @apply flex-1 flex flex-col;
    @apply max-w-4xl mx-auto w-full;
    @apply p-6;
  }
</style>