<script lang="ts">
  import { onMount } from 'svelte';
  import ThemeToggle from './ThemeToggle.svelte';
  import { theme, isDark } from '$lib/stores/theme';
  
  export let title = 'Prescription';
  export let showNavigation = true;
  
  // Navigation items
  const navItems = [
    { href: '/', label: 'Entries', icon: '📝' },
    { href: '/search', label: 'Search', icon: '🔍' },
    { href: '/tags', label: 'Tags', icon: '🏷️' },
    { href: '/ai', label: 'AI Chat', icon: '🤖' },
    { href: '/settings', label: 'Settings', icon: '⚙️' }
  ];
  
  let currentPath = '/';
  
  onMount(() => {
    // In a real app, this would be from $page.url.pathname
    currentPath = window.location.pathname;
  });
</script>

<div class="app-layout">
  <!-- Header -->
  <header class="app-header">
    <div class="header-content">
      <div class="header-left">
        <h1 class="app-title">
          <span class="app-icon">💊</span>
          {title}
        </h1>
        <p class="app-subtitle">Personal Knowledge Management</p>
      </div>
      
      <div class="header-right">
        <ThemeToggle />
      </div>
    </div>
    
    {#if showNavigation}
      <nav class="app-nav" aria-label="Main navigation">
        <div class="nav-content">
          {#each navItems as item}
            <a
              href={item.href}
              class="nav-item"
              class:active={currentPath === item.href}
              aria-current={currentPath === item.href ? 'page' : undefined}
            >
              <span class="nav-icon">{item.icon}</span>
              <span class="nav-label">{item.label}</span>
            </a>
          {/each}
        </div>
      </nav>
    {/if}
  </header>
  
  <!-- Main Content -->
  <main class="app-main">
    <div class="main-content">
      <slot />
    </div>
  </main>
  
  <!-- Footer -->
  <footer class="app-footer">
    <div class="footer-content">
      <p class="footer-text">
        Prescription &copy; 2025 - Privacy-first knowledge management
      </p>
      <div class="footer-links">
        <a href="/about" class="footer-link">About</a>
        <a href="/privacy" class="footer-link">Privacy</a>
        <a href="/help" class="footer-link">Help</a>
      </div>
    </div>
  </footer>
</div>

<style>
  .app-layout {
    @apply min-h-screen flex flex-col;
    @apply bg-surface-50 dark:bg-surface-900;
    @apply text-surface-900 dark:text-surface-50;
  }
  
  /* Header Styles */
  .app-header {
    @apply bg-white dark:bg-surface-800;
    @apply border-b border-surface-200 dark:border-surface-700;
    @apply sticky top-0 z-40;
    @apply shadow-sm;
  }
  
  .header-content {
    @apply max-w-7xl mx-auto px-4 sm:px-6 lg:px-8;
    @apply flex items-center justify-between py-4;
  }
  
  .header-left {
    @apply flex flex-col gap-1;
  }
  
  .app-title {
    @apply text-2xl font-bold flex items-center gap-2;
    @apply text-surface-900 dark:text-surface-50;
  }
  
  .app-icon {
    @apply text-2xl;
  }
  
  .app-subtitle {
    @apply text-sm text-surface-600 dark:text-surface-400;
    @apply font-medium;
  }
  
  .header-right {
    @apply flex items-center gap-4;
  }
  
  /* Navigation Styles */
  .app-nav {
    @apply border-t border-surface-200 dark:border-surface-700;
    @apply bg-surface-50 dark:bg-surface-800/50;
  }
  
  .nav-content {
    @apply max-w-7xl mx-auto px-4 sm:px-6 lg:px-8;
    @apply flex items-center gap-1;
    @apply overflow-x-auto;
    @apply py-2;
  }
  
  .nav-item {
    @apply flex items-center gap-2 px-4 py-2 rounded-lg;
    @apply text-surface-600 dark:text-surface-400;
    @apply hover:text-surface-900 dark:hover:text-surface-100;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply transition-colors duration-200;
    @apply whitespace-nowrap;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
    @apply text-sm font-medium;
  }
  
  .nav-item.active {
    @apply text-primary-600 dark:text-primary-400;
    @apply bg-primary-50 dark:bg-primary-950/30;
  }
  
  .nav-icon {
    @apply text-base;
  }
  
  .nav-label {
    @apply hidden sm:block;
  }
  
  /* Main Content Styles */
  .app-main {
    @apply flex-1 flex flex-col;
  }
  
  .main-content {
    @apply flex-1;
    @apply max-w-7xl mx-auto w-full;
    @apply px-4 sm:px-6 lg:px-8 py-6;
  }
  
  /* Footer Styles */
  .app-footer {
    @apply bg-white dark:bg-surface-800;
    @apply border-t border-surface-200 dark:border-surface-700;
    @apply mt-auto;
  }
  
  .footer-content {
    @apply max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-6;
    @apply flex flex-col sm:flex-row items-center justify-between gap-4;
  }
  
  .footer-text {
    @apply text-sm text-surface-600 dark:text-surface-400;
  }
  
  .footer-links {
    @apply flex items-center gap-6;
  }
  
  .footer-link {
    @apply text-sm text-surface-600 dark:text-surface-400;
    @apply hover:text-surface-900 dark:hover:text-surface-100;
    @apply transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20 rounded;
  }
  
  /* Responsive adjustments */
  @media (max-width: 640px) {
    .nav-label {
      @apply block;
    }
    
    .nav-content {
      @apply gap-2;
    }
    
    .nav-item {
      @apply flex-col gap-1 px-3 py-2 text-xs;
    }
    
    .nav-icon {
      @apply text-lg;
    }
  }
</style>