<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import ChatMessage from './ChatMessage.svelte';
  import ChatInput from './ChatInput.svelte';
  import ModelSelector from './ModelSelector.svelte';
  import ContextSelector from './ContextSelector.svelte';
  
  // Types
  interface ChatMessage {
    role: 'user' | 'assistant' | 'system';
    content: string;
    timestamp: number;
    images?: string[];
  }
  
  interface ChatSession {
    id: string;
    title: string;
    messages: ChatMessage[];
    model: string;
    created_at: number;
    updated_at: number;
  }
  
  interface ModelInfo {
    name: string;
    modified_at: string;
    size: number;
    digest: string;
  }
  
  // State
  let currentSession: ChatSession | null = null;
  let sessions: ChatSession[] = [];
  let messages: ChatMessage[] = [];
  let availableModels: ModelInfo[] = [];
  let selectedModel = '';
  let isLoading = false;
  let isStreaming = false;
  let streamingMessage = '';
  let error: string | null = null;
  let chatContainer: HTMLElement;
  let showModelSelector = false;
  let showContextSelector = false;
  let selectedContext: string[] = [];
  
  // Session management
  function generateSessionId(): string {
    return `chat-${Date.now()}-${Math.random().toString(36).substr(2, 9)}`;
  }
  
  function createNewSession(): ChatSession {
    const session: ChatSession = {
      id: generateSessionId(),
      title: 'New Chat',
      messages: [],
      model: selectedModel,
      created_at: Date.now(),
      updated_at: Date.now()
    };
    return session;
  }
  
  function saveSession(session: ChatSession) {
    session.updated_at = Date.now();
    
    // Update or add session
    const existingIndex = sessions.findIndex(s => s.id === session.id);
    if (existingIndex >= 0) {
      sessions[existingIndex] = session;
    } else {
      sessions = [session, ...sessions];
    }
    
    // Save to localStorage
    localStorage.setItem('chat-sessions', JSON.stringify(sessions));
    
    // Generate title from first user message if still "New Chat"
    if (session.title === 'New Chat' && session.messages.length > 0) {
      const firstUserMessage = session.messages.find(m => m.role === 'user');
      if (firstUserMessage) {
        session.title = firstUserMessage.content.slice(0, 50) + (firstUserMessage.content.length > 50 ? '...' : '');
        localStorage.setItem('chat-sessions', JSON.stringify(sessions));
      }
    }
  }
  
  function loadSessions() {
    try {
      const saved = localStorage.getItem('chat-sessions');
      if (saved) {
        sessions = JSON.parse(saved);
      }
    } catch (e) {
      console.error('Failed to load chat sessions:', e);
      sessions = [];
    }
  }
  
  function selectSession(session: ChatSession) {
    currentSession = session;
    messages = [...session.messages];
    selectedModel = session.model;
    scrollToBottom();
  }
  
  function startNewChat() {
    currentSession = createNewSession();
    messages = [];
    error = null;
    scrollToBottom();
  }
  
  // Model management
  async function loadModels() {
    try {
      availableModels = await invoke('ai_list_models');
      if (availableModels.length > 0 && !selectedModel) {
        selectedModel = availableModels[0].name;
      }
    } catch (e) {
      console.error('Failed to load models:', e);
      error = `Failed to load AI models: ${e}`;
    }
  }
  
  async function setModel(model: string) {
    try {
      await invoke('ai_set_default_model', { model });
      selectedModel = model;
      if (currentSession) {
        currentSession.model = model;
        saveSession(currentSession);
      }
      showModelSelector = false;
    } catch (e) {
      console.error('Failed to set model:', e);
      error = `Failed to set model: ${e}`;
    }
  }
  
  // Chat functionality
  async function sendMessage(content: string) {
    if (!content.trim() || isLoading) return;
    
    // Ensure we have a current session
    if (!currentSession) {
      currentSession = createNewSession();
    }
    
    // Create user message
    const userMessage: ChatMessage = {
      role: 'user',
      content: content.trim(),
      timestamp: Date.now()
    };
    
    // Add user message to chat
    messages = [...messages, userMessage];
    currentSession.messages = messages;
    
    isLoading = true;
    isStreaming = true;
    streamingMessage = '';
    error = null;
    
    await tick();
    scrollToBottom();
    
    try {
      // Prepare messages for API (include context if selected)
      let chatMessages = [...messages];
      
      // Add context from selected entries if any
      if (selectedContext.length > 0) {
        const contextContent = await getContextContent(selectedContext);
        if (contextContent) {
          const systemMessage: ChatMessage = {
            role: 'system',
            content: `You are helping the user analyze and discuss their journal entries. Here is the relevant context from their entries:\n\n${contextContent}\n\nPlease provide helpful insights and engage in a meaningful conversation about their content.`,
            timestamp: Date.now()
          };
          chatMessages = [systemMessage, ...chatMessages];
        }
      }
      
      // Call AI service
      const response = await invoke('ai_chat_completion', {
        messages: chatMessages.map(m => ({
          role: m.role,
          content: m.content,
          images: m.images || null
        })),
        options: {
          temperature: 0.7,
          top_p: 0.9,
          top_k: 40,
          repeat_penalty: 1.1
        }
      });
      
      // Create assistant message
      const assistantMessage: ChatMessage = {
        role: 'assistant',
        content: response.message.content,
        timestamp: Date.now()
      };
      
      // Add assistant message to chat
      messages = [...messages, assistantMessage];
      currentSession.messages = messages;
      
      // Save session
      saveSession(currentSession);
      
    } catch (e) {
      console.error('Chat completion failed:', e);
      error = `Failed to get AI response: ${e}`;
      
      // Remove the user message if there was an error
      messages = messages.slice(0, -1);
      if (currentSession) {
        currentSession.messages = messages;
      }
    } finally {
      isLoading = false;
      isStreaming = false;
      streamingMessage = '';
      await tick();
      scrollToBottom();
    }
  }
  
  async function getContextContent(entryIds: string[]): Promise<string | null> {
    try {
      const entriesContent = await invoke<[string, string][]>('get_entries_content', { entryIds: entryIds });
      if (entriesContent.length === 0) return null;
      
      const contextParts = entriesContent.map(([id, content]) => `Entry: ${content}`);
      return contextParts.join('\n\n');
    } catch (e) {
      console.error('Failed to get context content:', e);
      return null;
    }
  }
  
  // Utility functions
  async function scrollToBottom() {
    await tick();
    if (chatContainer) {
      chatContainer.scrollTop = chatContainer.scrollHeight;
    }
  }
  
  function clearError() {
    error = null;
  }
  
  async function exportChat() {
    if (!currentSession || currentSession.messages.length === 0) return;
    
    try {
      const chatData = {
        title: currentSession.title,
        model: currentSession.model,
        created_at: new Date(currentSession.created_at).toISOString(),
        messages: currentSession.messages.map(m => ({
          role: m.role,
          content: m.content,
          timestamp: new Date(m.timestamp).toISOString()
        }))
      };
      
      const blob = new Blob([JSON.stringify(chatData, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `${currentSession.title.replace(/[^a-zA-Z0-9]/g, '_')}_chat.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      console.error('Failed to export chat:', e);
      error = `Failed to export chat: ${e}`;
    }
  }
  
  // Lifecycle
  onMount(async () => {
    await loadModels();
    loadSessions();
    
    if (sessions.length > 0) {
      selectSession(sessions[0]);
    } else {
      startNewChat();
    }
  });
</script>

<div class="chat-interface">
  <!-- Chat Header -->
  <div class="chat-header">
    <div class="header-left">
      <h2 class="chat-title">
        {currentSession?.title || 'New Chat'}
      </h2>
      <div class="chat-info">
        <span class="model-info">
          Model: {selectedModel || 'Loading...'}
        </span>
        {#if selectedContext.length > 0}
          <span class="context-info">
            • Context: {selectedContext.length} entries
          </span>
        {/if}
      </div>
    </div>
    
    <div class="header-actions">
      <button
        class="action-btn"
        on:click={() => showContextSelector = !showContextSelector}
        title="Add context from entries"
      >
        📄
      </button>
      
      <button
        class="action-btn"
        on:click={() => showModelSelector = !showModelSelector}
        title="Select AI model"
      >
        ⚙️
      </button>
      
      <button
        class="action-btn"
        on:click={exportChat}
        disabled={!currentSession || currentSession.messages.length === 0}
        title="Export chat"
      >
        📤
      </button>
      
      <button
        class="action-btn primary"
        on:click={startNewChat}
        title="Start new chat"
      >
        ➕
      </button>
    </div>
  </div>
  
  <!-- Model Selector -->
  {#if showModelSelector}
    <ModelSelector
      {availableModels}
      {selectedModel}
      on:select={(e) => setModel(e.detail)}
      on:close={() => showModelSelector = false}
    />
  {/if}
  
  <!-- Context Selector -->
  {#if showContextSelector}
    <ContextSelector
      {selectedContext}
      on:select={(e) => selectedContext = e.detail}
      on:close={() => showContextSelector = false}
    />
  {/if}
  
  <!-- Error Display -->
  {#if error}
    <div class="error-banner">
      <div class="error-content">
        <span class="error-icon">⚠️</span>
        <span class="error-message">{error}</span>
        <button class="error-close" on:click={clearError}>✕</button>
      </div>
    </div>
  {/if}
  
  <!-- Chat Messages -->
  <div class="chat-messages" bind:this={chatContainer}>
    {#if messages.length === 0}
      <div class="empty-state">
        <div class="empty-icon">💬</div>
        <h3 class="empty-title">Start a conversation</h3>
        <p class="empty-description">
          Ask questions about your journal entries, get writing insights, or have a general conversation with AI.
        </p>
        <div class="suggestion-chips">
          <button 
            class="chip"
            on:click={() => sendMessage("Analyze the themes in my recent journal entries")}
          >
            Analyze my themes
          </button>
          <button 
            class="chip"
            on:click={() => sendMessage("Help me reflect on my recent thoughts")}
          >
            Help me reflect
          </button>
          <button 
            class="chip"
            on:click={() => sendMessage("What patterns do you see in my writing?")}
          >
            Find patterns
          </button>
        </div>
      </div>
    {/if}
    
    {#each messages as message (message.timestamp)}
      <ChatMessage {message} />
    {/each}
    
    {#if isStreaming && streamingMessage}
      <ChatMessage message={{
        role: 'assistant',
        content: streamingMessage,
        timestamp: Date.now()
      }} isStreaming={true} />
    {/if}
    
    {#if isLoading && !streamingMessage}
      <div class="loading-indicator">
        <div class="loading-dots">
          <div class="dot"></div>
          <div class="dot"></div>
          <div class="dot"></div>
        </div>
        <span class="loading-text">AI is thinking...</span>
      </div>
    {/if}
  </div>
  
  <!-- Chat Input -->
  <ChatInput
    on:send={(e) => sendMessage(e.detail)}
    disabled={isLoading}
    placeholder={isLoading ? "AI is responding..." : "Type your message..."}
  />
</div>

<style>
  .chat-interface {
    @apply flex flex-col h-full;
    @apply bg-white dark:bg-surface-900;
    @apply border border-surface-200 dark:border-surface-700;
    @apply rounded-lg overflow-hidden;
  }
  
  /* Header */
  .chat-header {
    @apply flex items-center justify-between;
    @apply px-4 py-3;
    @apply bg-surface-50 dark:bg-surface-800;
    @apply border-b border-surface-200 dark:border-surface-700;
  }
  
  .header-left {
    @apply flex flex-col gap-1;
  }
  
  .chat-title {
    @apply text-lg font-semibold;
    @apply text-surface-900 dark:text-surface-50;
  }
  
  .chat-info {
    @apply flex items-center gap-2;
    @apply text-xs text-surface-600 dark:text-surface-400;
  }
  
  .model-info,
  .context-info {
    @apply font-medium;
  }
  
  .header-actions {
    @apply flex items-center gap-2;
  }
  
  .action-btn {
    @apply w-8 h-8 flex items-center justify-center;
    @apply text-surface-600 dark:text-surface-400;
    @apply hover:text-surface-900 dark:hover:text-surface-100;
    @apply hover:bg-surface-100 dark:hover:bg-surface-700;
    @apply rounded-md transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  .action-btn:disabled {
    @apply opacity-50 cursor-not-allowed;
    @apply hover:text-surface-600 dark:hover:text-surface-400;
    @apply hover:bg-transparent;
  }
  
  .action-btn.primary {
    @apply bg-primary-500 text-white;
    @apply hover:bg-primary-600;
  }
  
  /* Error Banner */
  .error-banner {
    @apply bg-red-50 dark:bg-red-950/20;
    @apply border-b border-red-200 dark:border-red-800;
  }
  
  .error-content {
    @apply flex items-center gap-3 px-4 py-3;
  }
  
  .error-icon {
    @apply text-red-500;
  }
  
  .error-message {
    @apply flex-1 text-sm text-red-700 dark:text-red-300;
  }
  
  .error-close {
    @apply text-red-500 hover:text-red-700 dark:hover:text-red-300;
    @apply w-6 h-6 flex items-center justify-center;
    @apply rounded transition-colors duration-200;
  }
  
  /* Messages */
  .chat-messages {
    @apply flex-1 overflow-y-auto;
    @apply p-4 space-y-4;
  }
  
  /* Empty State */
  .empty-state {
    @apply flex flex-col items-center justify-center;
    @apply h-full text-center;
    @apply py-12;
  }
  
  .empty-icon {
    @apply text-6xl mb-4;
  }
  
  .empty-title {
    @apply text-xl font-semibold mb-2;
    @apply text-surface-900 dark:text-surface-50;
  }
  
  .empty-description {
    @apply text-surface-600 dark:text-surface-400;
    @apply max-w-md leading-relaxed mb-6;
  }
  
  .suggestion-chips {
    @apply flex flex-wrap gap-2 justify-center;
  }
  
  .chip {
    @apply px-3 py-2 text-sm;
    @apply bg-surface-100 dark:bg-surface-800;
    @apply text-surface-700 dark:text-surface-300;
    @apply hover:bg-surface-200 dark:hover:bg-surface-700;
    @apply rounded-full transition-colors duration-200;
    @apply focus:outline-none focus:ring-2 focus:ring-primary-500/20;
  }
  
  /* Loading */
  .loading-indicator {
    @apply flex items-center gap-3;
    @apply p-4 text-surface-600 dark:text-surface-400;
  }
  
  .loading-dots {
    @apply flex gap-1;
  }
  
  .dot {
    @apply w-2 h-2 bg-current rounded-full;
    animation: pulse 1.4s ease-in-out infinite both;
  }
  
  .dot:nth-child(1) { animation-delay: -0.32s; }
  .dot:nth-child(2) { animation-delay: -0.16s; }
  
  .loading-text {
    @apply text-sm;
  }
  
  @keyframes pulse {
    0%, 80%, 100% { opacity: 0.3; }
    40% { opacity: 1; }
  }
</style>