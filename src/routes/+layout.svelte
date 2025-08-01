<script lang="ts">
  import '../app.css';
  import AppLayout from '$lib/components/AppLayout.svelte';
  import { onMount } from 'svelte';
  import { initializeAutoSave } from '$lib/stores/autosave';
  
  // Initialize theme system on mount
  onMount(() => {
    // Theme initialization is handled in the theme store
    
    // Initialize auto-save system
    initializeAutoSave();
  });
</script>

<AppLayout>
  <slot />
</AppLayout>

<style>
  :global(html) {
    scroll-behavior: smooth;
  }
  
  :global(body) {
    margin: 0;
    padding: 0;
    -webkit-font-smoothing: antialiased;
    -moz-osx-font-smoothing: grayscale;
  }
  
  :global(*, *::before, *::after) {
    box-sizing: border-box;
  }
  
  :global(a) {
    color: inherit;
    text-decoration: none;
  }
  
  :global(button) {
    font-family: inherit;
    cursor: pointer;
  }
  
  :global(input, textarea, select) {
    font-family: inherit;
  }
  
  :global(.sr-only) {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
</style>