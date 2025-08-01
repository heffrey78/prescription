<script lang="ts">
  import { theme, setTheme, getThemeIcon, type Theme } from '$lib/stores/theme';
  
  let isOpen = false;
  
  const themes: { value: Theme; label: string; icon: string }[] = [
    { value: 'light', label: 'Light', icon: '☀️' },
    { value: 'dark', label: 'Dark', icon: '🌙' },
    { value: 'system', label: 'System', icon: '🖥️' }
  ];
  
  function selectTheme(newTheme: Theme) {
    setTheme(newTheme);
    isOpen = false;
  }
  
  function toggleDropdown() {
    isOpen = !isOpen;
  }
  
  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      isOpen = false;
    }
  }
</script>

<!-- svelte-ignore a11y-no-noninteractive-element-interactions -->
<div class="relative" on:keydown={handleKeydown} role="group">
  <button
    type="button"
    class="theme-toggle-button"
    on:click={toggleDropdown}
    aria-label="Toggle theme"
    aria-expanded={isOpen}
    aria-haspopup="menu"
  >
    <span class="theme-icon">{getThemeIcon($theme)}</span>
    <svg
      class="dropdown-icon"
      class:rotated={isOpen}
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="currentColor"
    >
      <path d="M4.427 6.573L8 10.146l3.573-3.573a.5.5 0 01.707.707L8.354 11.207a.5.5 0 01-.708 0L3.72 7.28a.5.5 0 11.707-.707z"/>
    </svg>
  </button>
  
  {#if isOpen}
    <div class="theme-dropdown" role="menu">
      {#each themes as themeOption}
        <button
          class="theme-option"
          class:active={$theme === themeOption.value}
          on:click={() => selectTheme(themeOption.value)}
          role="menuitem"
        >
          <span class="theme-option-icon">{themeOption.icon}</span>
          <span class="theme-option-label">{themeOption.label}</span>
          {#if $theme === themeOption.value}
            <svg
              class="check-icon"
              width="16"
              height="16"
              viewBox="0 0 16 16"
              fill="currentColor"
            >
              <path d="M13.854 3.646a.5.5 0 010 .708l-7 7a.5.5 0 01-.708 0l-3.5-3.5a.5.5 0 11.708-.708L6.5 10.293l6.646-6.647a.5.5 0 01.708 0z"/>
            </svg>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<!-- Click outside to close -->
{#if isOpen}
  <div
    class="theme-overlay"
    on:click={() => isOpen = false}
    aria-hidden="true"
  ></div>
{/if}

<style>
  .theme-toggle-button {
    @apply flex items-center gap-2 px-3 py-2 rounded-lg;
    @apply bg-surface-100 dark:bg-surface-800 hover:bg-surface-200 dark:hover:bg-surface-700;
    @apply border border-surface-200 dark:border-surface-700;
    @apply text-surface-700 dark:text-surface-300;
    @apply transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  .theme-icon {
    @apply text-lg leading-none;
  }
  
  .dropdown-icon {
    @apply transition-transform duration-200;
  }
  
  .dropdown-icon.rotated {
    @apply rotate-180;
  }
  
  .theme-dropdown {
    @apply absolute right-0 top-full mt-2 w-36;
    @apply bg-white dark:bg-surface-800 border border-surface-200 dark:border-surface-700;
    @apply rounded-lg shadow-lg z-50;
    @apply py-1;
  }
  
  .theme-option {
    @apply w-full flex items-center gap-3 px-3 py-2 text-left;
    @apply text-surface-700 dark:text-surface-300;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply transition-colors duration-150;
    @apply focus:outline-none focus:bg-surface-100 dark:focus:bg-surface-700;
  }
  
  .theme-option.active {
    @apply text-primary-600 dark:text-primary-400;
    @apply bg-primary-50 dark:bg-primary-950/30;
  }
  
  .theme-option-icon {
    @apply text-base leading-none;
  }
  
  .theme-option-label {
    @apply flex-1 text-sm font-medium;
  }
  
  .check-icon {
    @apply text-primary-600 dark:text-primary-400;
  }
  
  .theme-overlay {
    @apply fixed inset-0 z-40;
  }
</style>