import { writable } from 'svelte/store';
import { browser } from '$app/environment';

export type Theme = 'light' | 'dark' | 'system';

// Get initial theme from localStorage or default to system
function getInitialTheme(): Theme {
  if (browser) {
    const stored = localStorage.getItem('prescription-theme') as Theme;
    if (stored && ['light', 'dark', 'system'].includes(stored)) {
      return stored;
    }
  }
  return 'system';
}

// Determine if dark mode should be active
function getIsDark(theme: Theme): boolean {
  if (!browser) return false;
  
  if (theme === 'system') {
    return window.matchMedia('(prefers-color-scheme: dark)').matches;
  }
  return theme === 'dark';
}

// Create theme store
export const theme = writable<Theme>(getInitialTheme());
export const isDark = writable<boolean>(false);

// Initialize theme system
if (browser) {
  const initialTheme = getInitialTheme();
  const initialIsDark = getIsDark(initialTheme);
  
  theme.set(initialTheme);
  isDark.set(initialIsDark);
  
  // Apply theme to document
  applyTheme(initialIsDark);
  
  // Listen for system theme changes
  const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
  mediaQuery.addEventListener('change', (e) => {
    theme.subscribe(currentTheme => {
      if (currentTheme === 'system') {
        isDark.set(e.matches);
        applyTheme(e.matches);
      }
    })();
  });
}

// Apply theme to document
function applyTheme(dark: boolean) {
  if (!browser) return;
  
  const root = document.documentElement;
  if (dark) {
    root.classList.add('dark');
  } else {
    root.classList.remove('dark');
  }
}

// Theme management functions
export function setTheme(newTheme: Theme) {
  if (!browser) return;
  
  theme.set(newTheme);
  localStorage.setItem('prescription-theme', newTheme);
  
  const dark = getIsDark(newTheme);
  isDark.set(dark);
  applyTheme(dark);
}

export function toggleTheme() {
  theme.subscribe(currentTheme => {
    const newTheme = currentTheme === 'light' ? 'dark' : 'light';
    setTheme(newTheme);
  })();
}

export function getThemeIcon(currentTheme: Theme): string {
  switch (currentTheme) {
    case 'light':
      return '☀️';
    case 'dark':
      return '🌙';
    case 'system':
      return '🖥️';
    default:
      return '🌙';
  }
}