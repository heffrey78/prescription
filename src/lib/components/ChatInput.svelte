<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  
  export let disabled = false;
  export let placeholder = 'Type your message...';
  
  const dispatch = createEventDispatcher<{ send: string }>();
  
  let inputText = '';
  let textArea: HTMLTextAreaElement;
  let isComposing = false;
  
  function handleSubmit() {
    if (!inputText.trim() || disabled || isComposing) return;
    
    const message = inputText.trim();
    inputText = '';
    resizeTextArea();
    dispatch('send', message);
  }
  
  function handleKeyDown(event: KeyboardEvent) {
    if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault();
      handleSubmit();
    }
  }
  
  function handleInput() {
    resizeTextArea();
  }
  
  function resizeTextArea() {
    if (textArea) {
      textArea.style.height = 'auto';
      textArea.style.height = Math.min(textArea.scrollHeight, 120) + 'px';
    }
  }
  
  function handleCompositionStart() {
    isComposing = true;
  }
  
  function handleCompositionEnd() {
    isComposing = false;
  }
  
  function focusInput() {
    textArea?.focus();
  }
  
  // Auto-focus on mount
  import { onMount } from 'svelte';
  onMount(() => {
    setTimeout(focusInput, 100);
  });
</script>

<div class="chat-input">
  <div class="input-container">
    <!-- Text Input -->
    <div class="input-wrapper">
      <textarea
        bind:this={textArea}
        bind:value={inputText}
        {placeholder}
        {disabled}
        rows="1"
        class="message-input"
        on:keydown={handleKeyDown}
        on:input={handleInput}
        on:compositionstart={handleCompositionStart}
        on:compositionend={handleCompositionEnd}
      ></textarea>
      
      <!-- Input Actions -->
      <div class="input-actions">
        <button
          class="send-button"
          {disabled}
          class:active={inputText.trim() && !disabled}
          on:click={handleSubmit}
          title="Send message (Enter)"
          aria-label="Send message"
        >
          <svg class="send-icon" viewBox="0 0 20 20" fill="currentColor">
            <path d="M10.894 2.553a1 1 0 00-1.788 0l-7 14a1 1 0 001.169 1.409l5-1.429A1 1 0 009 15.571V11a1 1 0 112 0v4.571a1 1 0 00.725.962l5 1.428a1 1 0 001.17-1.408l-7-14z"/>
          </svg>
        </button>
      </div>
    </div>
    
    <!-- Helper Text -->
    <div class="input-helper">
      <div class="helper-left">
        <span class="helper-text">
          Press <kbd>Enter</kbd> to send, <kbd>Shift+Enter</kbd> for new line
        </span>
      </div>
      
      <div class="helper-right">
        <span class="character-count" class:warning={inputText.length > 4000}>
          {inputText.length}
        </span>
      </div>
    </div>
  </div>
</div>

<style>
  .chat-input {
    @apply flex-shrink-0;
    @apply border-t border-surface-200 dark:border-surface-700;
    @apply bg-white dark:bg-surface-900;
  }
  
  .input-container {
    @apply p-4;
  }
  
  .input-wrapper {
    @apply relative flex items-end gap-2;
    @apply bg-surface-50 dark:bg-surface-800;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-lg;
    @apply focus-within:ring-2 focus-within:ring-primary-500/20;
    @apply focus-within:border-primary-300 dark:focus-within:border-primary-700;
    @apply transition-all duration-200;
  }
  
  .message-input {
    @apply flex-1 resize-none;
    @apply bg-transparent border-none outline-none;
    @apply text-surface-900 dark:text-surface-100;
    @apply placeholder-surface-500 dark:placeholder-surface-400;
    @apply px-3 py-3;
    @apply text-sm leading-5;
    @apply min-h-[44px] max-h-[120px];
  }
  
  .message-input:disabled {
    @apply cursor-not-allowed opacity-50;
  }
  
  .input-actions {
    @apply flex items-end p-2;
  }
  
  .send-button {
    @apply w-8 h-8 flex items-center justify-center;
    @apply rounded-md transition-all duration-200;
    @apply text-surface-400 dark:text-surface-500;
    @apply hover:text-surface-600 dark:hover:text-surface-300;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  .send-button:disabled {
    @apply cursor-not-allowed opacity-50;
    @apply hover:text-surface-400 dark:hover:text-surface-500;
  }
  
  .send-button.active {
    @apply bg-primary-500 text-white;
    @apply hover:bg-primary-600;
    @apply shadow-sm;
  }
  
  .send-button.active:disabled {
    @apply bg-surface-300 dark:bg-surface-600;
    @apply text-surface-500 dark:text-surface-400;
    @apply hover:bg-surface-300 dark:hover:bg-surface-600;
  }
  
  .send-icon {
    @apply w-4 h-4;
  }
  
  /* Helper Text */
  .input-helper {
    @apply flex items-center justify-between;
    @apply mt-2 px-1;
  }
  
  .helper-left {
    @apply flex items-center gap-2;
  }
  
  .helper-text {
    @apply text-xs text-surface-500 dark:text-surface-400;
  }
  
  .helper-text kbd {
    @apply bg-surface-200 dark:bg-surface-700;
    @apply text-surface-700 dark:text-surface-300;
    @apply px-1.5 py-0.5 rounded text-xs;
    @apply font-mono;
  }
  
  .helper-right {
    @apply flex items-center gap-2;
  }
  
  .character-count {
    @apply text-xs text-surface-500 dark:text-surface-400;
    @apply font-mono;
  }
  
  .character-count.warning {
    @apply text-orange-500 dark:text-orange-400;
  }
  
  /* Mobile optimizations */
  @media (max-width: 640px) {
    .input-container {
      @apply p-3;
    }
    
    .helper-text {
      @apply hidden;
    }
    
    .message-input {
      @apply px-3 py-2;
      @apply text-base; /* Prevent zoom on iOS */
    }
  }
</style>