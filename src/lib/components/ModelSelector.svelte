<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { fade, slide } from 'svelte/transition';
  
  export let availableModels: Array<{
    name: string;
    modified_at: string;
    size: number;
    digest: string;
  }> = [];
  export let selectedModel: string = '';
  
  const dispatch = createEventDispatcher<{
    select: string;
    close: void;
  }>();
  
  function selectModel(modelName: string) {
    dispatch('select', modelName);
  }
  
  function closeSelector() {
    dispatch('close');
  }
  
  function formatModelSize(bytes: number): string {
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    if (bytes === 0) return '0 B';
    const i = Math.floor(Math.log(bytes) / Math.log(1024));
    return Math.round((bytes / Math.pow(1024, i)) * 100) / 100 + ' ' + sizes[i];
  }
  
  function formatModelDate(dateString: string): string {
    try {
      const date = new Date(dateString);
      return date.toLocaleDateString();
    } catch {
      return 'Unknown';
    }
  }
  
  function getModelDisplayName(name: string): string {
    // Clean up model names for display
    return name.replace(/[_-]/g, ' ').replace(/\b\w/g, l => l.toUpperCase());
  }
  
  function getModelCategory(name: string): string {
    const nameLower = name.toLowerCase();
    if (nameLower.includes('llama')) return 'LLaMA';
    if (nameLower.includes('mistral')) return 'Mistral';
    if (nameLower.includes('phi')) return 'Phi';
    if (nameLower.includes('gemma')) return 'Gemma';
    if (nameLower.includes('qwen')) return 'Qwen';
    if (nameLower.includes('codegemma')) return 'Code';
    if (nameLower.includes('codellama')) return 'Code';
    return 'Other';
  }
  
  // Group models by category
  $: groupedModels = availableModels.reduce((groups, model) => {
    const category = getModelCategory(model.name);
    if (!groups[category]) {
      groups[category] = [];
    }
    groups[category].push(model);
    return groups;
  }, {} as Record<string, typeof availableModels>);
  
  // Sort categories
  $: sortedCategories = Object.keys(groupedModels).sort((a, b) => {
    const order = ['LLaMA', 'Mistral', 'Phi', 'Gemma', 'Qwen', 'Code', 'Other'];
    return order.indexOf(a) - order.indexOf(b);
  });
</script>

<!-- Backdrop -->
<div 
  class="selector-backdrop"
  transition:fade={{ duration: 200 }}
  on:click={closeSelector}
  on:keydown={(e) => e.key === 'Escape' && closeSelector()}
  role="button"
  tabindex="-1"
>
  <!-- Selector Panel -->
  <div 
    class="selector-panel"
    transition:slide={{ duration: 300 }}
    on:click|stopPropagation
    on:keydown={(e) => e.key === 'Escape' && closeSelector()}
    role="dialog"
    aria-labelledby="model-selector-title"
    tabindex="0"
  >
    <!-- Header -->
    <div class="selector-header">
      <h3 id="model-selector-title" class="selector-title">
        Select AI Model
      </h3>
      <button
        class="close-button"
        on:click={closeSelector}
        title="Close"
      >
        ✕
      </button>
    </div>
    
    <!-- Content -->
    <div class="selector-content">
      {#if availableModels.length === 0}
        <div class="empty-state">
          <div class="empty-icon">🤖</div>
          <p class="empty-text">No AI models available</p>
          <p class="empty-subtext">Make sure Ollama is running and has models installed</p>
        </div>
      {:else}
        <div class="models-list">
          {#each sortedCategories as category}
            <div class="model-category">
              <h4 class="category-title">{category}</h4>
              <div class="category-models">
                {#each groupedModels[category] as model}
                  <button
                    class="model-item"
                    class:selected={model.name === selectedModel}
                    on:click={() => selectModel(model.name)}
                  >
                    <div class="model-info">
                      <div class="model-name">
                        {getModelDisplayName(model.name)}
                      </div>
                      <div class="model-details">
                        <span class="model-size">
                          {formatModelSize(model.size)}
                        </span>
                        <span class="model-date">
                          Updated {formatModelDate(model.modified_at)}
                        </span>
                      </div>
                    </div>
                    
                    {#if model.name === selectedModel}
                      <div class="selected-indicator">
                        ✓
                      </div>
                    {/if}
                  </button>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
    
    <!-- Footer -->
    <div class="selector-footer">
      <p class="footer-text">
        Models are provided by Ollama running locally on your machine
      </p>
    </div>
  </div>
</div>

<style>
  .selector-backdrop {
    @apply fixed inset-0 z-50;
    @apply bg-black/20 dark:bg-black/40;
    @apply flex items-start justify-center;
    @apply p-4 pt-16;
  }
  
  .selector-panel {
    @apply bg-white dark:bg-surface-800;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-lg shadow-xl;
    @apply w-full max-w-md;
    @apply max-h-[80vh] flex flex-col;
  }
  
  /* Header */
  .selector-header {
    @apply flex items-center justify-between;
    @apply px-4 py-3;
    @apply border-b border-surface-200 dark:border-surface-700;
  }
  
  .selector-title {
    @apply text-lg font-semibold;
    @apply text-surface-900 dark:text-surface-50;
  }
  
  .close-button {
    @apply w-8 h-8 flex items-center justify-center;
    @apply text-surface-500 dark:text-surface-400;
    @apply hover:text-surface-700 dark:hover:text-surface-200;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply rounded-md transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  /* Content */
  .selector-content {
    @apply flex-1 overflow-y-auto;
    @apply p-4;
  }
  
  /* Empty State */
  .empty-state {
    @apply text-center py-8;
  }
  
  .empty-icon {
    @apply text-4xl mb-3;
  }
  
  .empty-text {
    @apply text-surface-900 dark:text-surface-100;
    @apply font-medium mb-1;
  }
  
  .empty-subtext {
    @apply text-sm text-surface-600 dark:text-surface-400;
  }
  
  /* Models List */
  .models-list {
    @apply space-y-4;
  }
  
  .model-category {
    @apply space-y-2;
  }
  
  .category-title {
    @apply text-sm font-semibold;
    @apply text-surface-700 dark:text-surface-300;
    @apply px-2;
  }
  
  .category-models {
    @apply space-y-1;
  }
  
  .model-item {
    @apply w-full flex items-center justify-between;
    @apply p-3 rounded-lg;
    @apply text-left;
    @apply bg-surface-50 dark:bg-surface-900;
    @apply hover:bg-surface-100 dark:hover:bg-surface-800;
    @apply border border-transparent;
    @apply transition-all duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  .model-item.selected {
    @apply bg-primary-50 dark:bg-primary-950/30;
    @apply border-primary-200 dark:border-primary-800;
    @apply text-primary-900 dark:text-primary-100;
  }
  
  .model-info {
    @apply flex-1 min-w-0;
  }
  
  .model-name {
    @apply font-medium;
    @apply text-surface-900 dark:text-surface-100;
    @apply truncate;
  }
  
  .model-item.selected .model-name {
    @apply text-primary-900 dark:text-primary-100;
  }
  
  .model-details {
    @apply flex items-center gap-2;
    @apply text-xs text-surface-600 dark:text-surface-400;
    @apply mt-1;
  }
  
  .model-item.selected .model-details {
    @apply text-primary-700 dark:text-primary-300;
  }
  
  .model-size,
  .model-date {
    @apply font-mono;
  }
  
  .selected-indicator {
    @apply w-6 h-6 flex items-center justify-center;
    @apply bg-primary-500 text-white;
    @apply rounded-full text-sm;
    @apply flex-shrink-0;
  }
  
  /* Footer */
  .selector-footer {
    @apply px-4 py-3;
    @apply border-t border-surface-200 dark:border-surface-700;
    @apply bg-surface-50 dark:bg-surface-800/50;
  }
  
  .footer-text {
    @apply text-xs text-surface-600 dark:text-surface-400;
    @apply text-center;
  }
  
  /* Mobile optimizations */
  @media (max-width: 640px) {
    .selector-backdrop {
      @apply p-2 pt-8;
    }
    
    .selector-panel {
      @apply max-h-[90vh];
    }
    
    .model-item {
      @apply p-2;
    }
    
    .model-name {
      @apply text-sm;
    }
    
    .model-details {
      @apply text-xs;
      @apply flex-col items-start gap-1;
    }
  }
</style>