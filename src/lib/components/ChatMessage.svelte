<script lang="ts">
  import { onMount } from 'svelte';
  
  export let message: {
    role: 'user' | 'assistant' | 'system';
    content: string;
    timestamp: number;
    images?: string[];
  };
  export let isStreaming = false;
  
  let messageElement: HTMLElement;
  let formattedContent = '';
  
  // Format message content with basic markdown-like formatting
  function formatContent(content: string): string {
    return content
      // Code blocks
      .replace(/```(\w+)?\n([\s\S]*?)\n```/g, '<pre class="code-block"><code class="language-$1">$2</code></pre>')
      // Inline code
      .replace(/`([^`]+)`/g, '<code class="inline-code">$1</code>')
      // Bold
      .replace(/\*\*(.*?)\*\*/g, '<strong>$1</strong>')
      // Italic
      .replace(/\*(.*?)\*/g, '<em>$1</em>')
      // Line breaks
      .replace(/\n/g, '<br>');
  }
  
  function formatTimestamp(timestamp: number): string {
    const date = new Date(timestamp);
    const now = new Date();
    const diffMs = now.getTime() - date.getTime();
    const diffMinutes = Math.floor(diffMs / (1000 * 60));
    const diffHours = Math.floor(diffMs / (1000 * 60 * 60));
    const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));
    
    if (diffMinutes < 1) return 'just now';
    if (diffMinutes < 60) return `${diffMinutes}m ago`;
    if (diffHours < 24) return `${diffHours}h ago`;
    if (diffDays < 7) return `${diffDays}d ago`;
    
    return date.toLocaleDateString();
  }
  
  function copyMessage() {
    navigator.clipboard.writeText(message.content).catch(console.error);
  }
  
  onMount(() => {
    formattedContent = formatContent(message.content);
  });
  
  $: if (message.content) {
    formattedContent = formatContent(message.content);
  }
</script>

<div 
  class="chat-message"
  class:user={message.role === 'user'}
  class:assistant={message.role === 'assistant'}
  class:system={message.role === 'system'}
  class:streaming={isStreaming}
  bind:this={messageElement}
>
  <div class="message-content">
    <!-- Avatar -->
    <div class="message-avatar">
      {#if message.role === 'user'}
        <div class="avatar user-avatar">👤</div>
      {:else if message.role === 'assistant'}
        <div class="avatar assistant-avatar">🤖</div>
      {:else}
        <div class="avatar system-avatar">ℹ️</div>
      {/if}
    </div>
    
    <!-- Message Body -->
    <div class="message-body">
      <!-- Header -->
      <div class="message-header">
        <span class="message-role">
          {#if message.role === 'user'}
            You
          {:else if message.role === 'assistant'}
            AI Assistant
          {:else}
            System
          {/if}
        </span>
        <span class="message-time">
          {formatTimestamp(message.timestamp)}
        </span>
      </div>
      
      <!-- Content -->
      <div class="message-text">
        {#if message.role === 'system'}
          <div class="system-message">
            {message.content}
          </div>
        {:else}
          <div class="formatted-content">
            {@html formattedContent}
          </div>
        {/if}
        
        {#if isStreaming}
          <span class="streaming-cursor">|</span>
        {/if}
      </div>
      
      <!-- Actions -->
      {#if !isStreaming && message.role !== 'system'}
        <div class="message-actions">
          <button
            class="action-button"
            on:click={copyMessage}
            title="Copy message"
          >
            📋
          </button>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .chat-message {
    @apply flex flex-col;
    @apply transition-all duration-200;
  }
  
  .chat-message.streaming {
    @apply animate-pulse;
  }
  
  .message-content {
    @apply flex gap-3;
  }
  
  /* Avatar */
  .message-avatar {
    @apply flex-shrink-0;
  }
  
  .avatar {
    @apply w-8 h-8 flex items-center justify-center;
    @apply rounded-full text-sm;
    @apply border border-surface-200 dark:border-surface-700;
  }
  
  .user-avatar {
    @apply bg-blue-50 dark:bg-blue-950/30;
    @apply text-blue-600 dark:text-blue-400;
    @apply border-blue-200 dark:border-blue-800;
  }
  
  .assistant-avatar {
    @apply bg-green-50 dark:bg-green-950/30;
    @apply text-green-600 dark:text-green-400;
    @apply border-green-200 dark:border-green-800;
  }
  
  .system-avatar {
    @apply bg-orange-50 dark:bg-orange-950/30;
    @apply text-orange-600 dark:text-orange-400;
    @apply border-orange-200 dark:border-orange-800;
  }
  
  /* Message Body */
  .message-body {
    @apply flex-1 min-w-0;
  }
  
  .message-header {
    @apply flex items-center justify-between gap-2 mb-2;
  }
  
  .message-role {
    @apply text-sm font-medium;
    @apply text-surface-900 dark:text-surface-100;
  }
  
  .message-time {
    @apply text-xs text-surface-500 dark:text-surface-500;
  }
  
  /* Content */
  .message-text {
    @apply relative;
    @apply text-surface-700 dark:text-surface-300;
    @apply leading-relaxed;
  }
  
  .system-message {
    @apply text-sm italic;
    @apply text-surface-600 dark:text-surface-400;
    @apply bg-surface-50 dark:bg-surface-800;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-md p-3;
  }
  
  .formatted-content {
    @apply break-words;
  }
  
  /* Formatted content styles */
  .formatted-content :global(strong) {
    @apply font-semibold text-surface-900 dark:text-surface-100;
  }
  
  .formatted-content :global(em) {
    @apply italic;
  }
  
  .formatted-content :global(.inline-code) {
    @apply bg-surface-100 dark:bg-surface-800;
    @apply text-surface-800 dark:text-surface-200;
    @apply px-1.5 py-0.5 rounded text-sm;
    @apply font-mono;
  }
  
  .formatted-content :global(.code-block) {
    @apply bg-surface-900 dark:bg-surface-950;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-md p-4 my-3;
    @apply overflow-x-auto;
  }
  
  .formatted-content :global(.code-block code) {
    @apply text-surface-100;
    @apply font-mono text-sm;
    @apply whitespace-pre;
  }
  
  .streaming-cursor {
    @apply inline-block w-0.5 h-4;
    @apply bg-primary-500;
    @apply ml-1;
    animation: blink 1s infinite;
  }
  
  @keyframes blink {
    0%, 50% { opacity: 1; }
    51%, 100% { opacity: 0; }
  }
  
  /* Actions */
  .message-actions {
    @apply flex items-center gap-1 mt-2;
    @apply opacity-0 transition-opacity duration-200;
  }
  
  .chat-message:hover .message-actions {
    @apply opacity-100;
  }
  
  .action-button {
    @apply w-6 h-6 flex items-center justify-center;
    @apply text-surface-400 dark:text-surface-500;
    @apply hover:text-surface-600 dark:hover:text-surface-300;
    @apply hover:bg-surface-100 dark:hover:bg-surface-800;
    @apply rounded transition-colors duration-200;
    @apply focus:outline-none focus:ring-1 focus:ring-primary-500/20;
  }
  
  /* User message alignment */
  .chat-message.user {
    @apply items-end;
  }
  
  .chat-message.user .message-content {
    @apply flex-row-reverse;
  }
  
  .chat-message.user .message-header {
    @apply text-right;
  }
  
  .chat-message.user .message-text {
    @apply bg-primary-50 dark:bg-primary-950/30;
    @apply border border-primary-200 dark:border-primary-800;
    @apply rounded-lg p-3;
    @apply text-primary-900 dark:text-primary-100;
  }
  
  /* Assistant message styling */
  .chat-message.assistant .message-text {
    @apply bg-surface-50 dark:bg-surface-800;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-lg p-3;
  }
</style>