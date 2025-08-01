# Prescription - Architecture Documentation

Generated on: 2025-07-25 14:23:16

## ADR-0010: Live Markdown Editor Implementation (Revised)

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 21:35:21
- **Updated**: 2025-07-23 21:35:21

- **Authors**: claude

### Context
Prescription requires a live markdown editing interface where users can write and see rendered markdown simultaneously in a single pane. The editor must support real-time preview, syntax highlighting, and seamless editing experience without separate preview windows. User specifically requested "live markdown edit/preview in one pane" rather than separate editor and preview panes. Web search revealed Carta as a mature Svelte-native markdown editor solution.

### Decision
Implement live markdown editing using Carta, a lightweight and extensible Svelte Markdown editor and viewer. Carta provides native live preview with scroll syncing, has no CodeMirror/ProseMirror dependencies for minimal bundle size, supports SvelteKit with SSR, and offers a comprehensive plugin ecosystem for syntax highlighting, emojis, and slash commands.

### Decision Drivers
- User requirement for single-pane live editing
- Native Svelte ecosystem integration
- Minimal development effort with mature solution
- Active maintenance and plugin ecosystem
- Performance requirements for real-time rendering
- Small bundle size for desktop application

### Considered Options
- Carta Svelte markdown editor
- svelte-inline-markdown-editor
- Custom editor with @humanspeak/svelte-markdown renderer
- EasyMDE integration
- ByteMD Svelte integration
- Build from scratch using contenteditable

### Consequences
**Positive**: ['Mature, well-maintained solution', 'Native Svelte integration with SvelteKit support', 'Extensible plugin architecture for future features', 'Small bundle size without CodeMirror/ProseMirror', 'Live preview with scroll syncing out of the box', 'Reduced development and maintenance effort']
**Negative**: ['External dependency on third-party library', 'Need to evaluate plugin compatibility and security', "Potential customization constraints within Carta's architecture", 'Requires sanitizer configuration for XSS protection']

---

## ADR-0009: Live Markdown Editor Implementation

- **Type**: ADR
- **Status**: Superseded
- **Created**: 2025-07-23 21:29:42
- **Updated**: 2025-07-23 21:29:42

- **Authors**: claude

### Context
Prescription requires a live markdown editing interface where users can write and see rendered markdown simultaneously in a single pane. The editor must support real-time preview, syntax highlighting, and seamless editing experience without separate preview windows. User specifically requested "live markdown edit/preview in one pane" rather than separate editor and preview panes.

### Decision
Implement a custom live markdown editor using a two-layer approach: a base text editor (either textarea with overlay styling or CodeMirror integration) combined with @humanspeak/svelte-markdown for rendering. Create a unified component that alternates between edit and rendered views on the same content area, or implements inline rendering of markdown elements while preserving editability.

### Decision Drivers
- User requirement for single-pane live editing
- Integration with Svelte ecosystem
- Performance requirements for real-time rendering
- Editability preservation during live preview
- Extensibility for future markdown features

### Considered Options
- EasyMDE with side-by-side mode disabled
- Custom editor with @humanspeak/svelte-markdown renderer
- Pure textarea with overlay rendering
- Adapt existing WYSIWYG solutions for markdown
- Build from scratch using contenteditable

### Consequences
**Positive**: ['Full control over live editing experience', 'Native Svelte integration and reactivity', 'Customizable to exact user requirements', 'No unnecessary features from generic editors']
**Negative**: ['Significant development effort required', 'Need to handle complex editing edge cases', 'Potential performance challenges with large documents', 'Maintenance burden for custom editor logic']

---

## ADR-0008: AI Service Resilience and Circuit Breaker Patterns

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 21:25:35
- **Updated**: 2025-07-23 21:25:35

- **Authors**: claude

### Context
Prescription requires local AI processing for content analysis, semantic search, and chat functionality. The application must remain functional even when AI services are unavailable or experiencing issues. Users expect reliable performance and graceful degradation when AI features encounter problems.

### Decision
Implement circuit breaker pattern with graceful degradation for AI service interactions. Use a state-based circuit breaker that monitors AI service health and automatically switches between CLOSED, OPEN, and HALF_OPEN states. When AI services fail, provide fallback functionality using traditional search and cached results.

### Decision Drivers
- Reliability requirements for offline/degraded AI scenarios
- User experience continuity during service interruptions
- Local AI service variability and resource constraints
- Privacy-first architecture with local processing dependencies

### Considered Options
- No resilience patterns (fail fast)
- Simple retry with exponential backoff
- Circuit breaker with graceful degradation
- Queue-based processing with background retry

### Consequences
**Positive**: ['Improved application reliability during AI service issues', 'Better user experience with fallback functionality', 'Reduced resource consumption during outage periods', 'Clear service health monitoring and observability']
**Negative**: ['Added complexity in error handling logic', 'Need to maintain fallback search implementations', 'Circuit breaker state management overhead', 'Potential inconsistency between AI and fallback results']

---

## ADR-0007: Search Architecture: Hybrid Full-Text and Semantic Search Integration

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 21:24:04
- **Updated**: 2025-07-23 21:24:04

- **Authors**: Technical Architect

### Context
Prescription requires comprehensive search capabilities that combine traditional keyword-based full-text search with AI-powered semantic search to help users discover relevant content regardless of exact terminology matches. The system must provide fast, accurate results across all personal content while supporting advanced filtering, result ranking, and query processing. Users need both precise keyword matching and conceptual similarity search, often simultaneously, to effectively explore their personal knowledge base.

### Decision
Implement a hybrid search architecture using SQLite FTS5 for full-text search and the modular vector pipeline for semantic search, with an intelligent query orchestrator that determines optimal search strategy based on query characteristics. Results from both engines are merged using a weighted scoring algorithm that considers relevance, recency, and user preferences. The system supports pure full-text, pure semantic, or hybrid search modes.

### Decision Drivers
- Comprehensive coverage of both exact and conceptual matches
- Fast response times for immediate search feedback
- Intelligent query routing based on content analysis
- Result quality through multi-signal ranking
- User control over search modes and preferences
- Integration with existing SQLite and vector storage
- Support for advanced filtering and faceted search

### Considered Options
- Hybrid FTS5 + Vector Pipeline
- Pure Vector Search with Keyword Extraction
- Pure Full-Text with Semantic Re-ranking
- Separate Search Engines with Manual Selection
- Sequential Search (FTS5 then Vector Fallback)

### Consequences
**Positive**: ['Comprehensive search coverage combining precision and recall', 'SQLite FTS5 provides fast keyword search with ranking', 'Semantic search discovers conceptually related content', 'Intelligent query orchestration optimizes search strategy', 'Unified result interface with consistent ranking', 'Supports advanced filtering across both search types', 'Leverages existing storage architecture efficiently']
**Negative**: ['Complex result merging and scoring algorithms required', 'Query orchestration logic adds system complexity', 'Potential latency from running multiple search engines', 'Result ranking tuning requires ongoing optimization']
**Risks**: ['Search result quality depends on merging algorithm effectiveness', 'Performance degradation with complex hybrid queries', 'User confusion with inconsistent result ordering', 'Maintenance complexity of dual search systems']

### Linked Requirements
- REQ-0002-FUNC-00: Advanced Search and Discovery System
- REQ-0005-FUNC-00: Full-Text Search Engine

---

## ADR-0006: Vector Embedding Storage Strategy: SQLite BLOB with Modular Processing Pipeline

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 21:22:35
- **Updated**: 2025-07-23 21:22:35

- **Authors**: Technical Architect

### Context
Prescription requires efficient storage and retrieval of vector embeddings for semantic search capabilities while maintaining modularity for future enhancements like re-ranking algorithms. The solution must handle embedding generation, storage, similarity calculations, and retrieval at scale for personal knowledge management. The architecture must be extensible to accommodate the rapidly evolving vector search landscape while providing excellent performance for thousands of entries with various embedding models and dimensions.

### Decision
Store vector embeddings as BLOB fields in SQLite with a modular processing pipeline architecture. Use a layered approach: embedding generation layer, storage abstraction layer, similarity computation layer, and result processing layer. This modular design allows swapping algorithms (similarity functions, re-ranking, filtering) without major architectural changes while leveraging SQLite's reliability and ACID guarantees.

### Decision Drivers
- Local-first architecture requirement
- Modular extensibility for re-ranking and new algorithms
- Integration with existing SQLite hybrid storage
- Performance for personal-scale datasets (thousands of entries)
- Memory efficiency and startup time
- Cross-platform compatibility
- Backup and data portability simplicity

### Considered Options
- SQLite BLOB storage with modular pipeline
- Separate vector database (Chroma/Qdrant)
- In-memory vector index with disk persistence
- File-based vector storage (HDF5/NPY)
- Hybrid SQLite + specialized vector library

### Consequences
**Positive**: ['Unified storage with metadata in single SQLite database', 'Modular pipeline enables algorithm swapping and enhancement', 'Excellent data integrity with ACID transactions', 'Simple backup strategy (single database file)', 'Cross-platform compatibility guaranteed', 'Memory-efficient lazy loading of embeddings', 'Easy integration with full-text search']
**Negative**: ['SQLite BLOB queries less optimized than specialized vector DBs', 'Manual implementation of vector similarity algorithms', 'Potential performance limitations with very large datasets', 'Limited built-in vector indexing capabilities']
**Risks**: ['Performance degradation with dataset growth beyond personal scale', 'Complexity of maintaining modular abstractions', 'Manual optimization required for similarity computations', 'Embedding dimension changes requiring schema migrations']

### Linked Requirements
- REQ-0003-TECH-00: Vector Embedding Storage and Retrieval System

---

## ADR-0005: UI Component Framework and Architecture: Svelte + SvelteUX for Tauri Frontend

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 21:20:50
- **Updated**: 2025-07-23 21:20:50

- **Authors**: Technical Architect

### Context
Prescription requires a modern, maintainable frontend within the Tauri desktop framework that supports component reusability, type safety, dark/light themes, accessibility compliance, and responsive design for different window sizes. The solution must integrate well with Tauri's Rust backend, provide excellent developer experience, and support complex UI requirements including live markdown editing, real-time search, and chat interfaces. The framework choice will impact long-term maintainability, bundle size, and performance for a privacy-first desktop application.

### Decision
Use Svelte with TypeScript as the frontend framework for the Tauri application, paired with SvelteUX component library for comprehensive UI components, accessibility compliance, and theming. Svelte's compile-time optimizations, smaller bundle sizes, and excellent TypeScript integration make it ideal for desktop applications requiring high performance and maintainability.

### Decision Drivers
- Bundle size optimization for desktop applications
- Compile-time performance optimizations
- TypeScript integration and type safety
- Component ecosystem maturity for desktop UI patterns
- Real-time UI updates (chat, search)
- Accessibility and responsive design support
- Developer experience and learning curve
- Tauri integration compatibility

### Considered Options
- Svelte + SvelteUX
- React + TypeScript
- Vue 3 + TypeScript
- Solid.js
- Vanilla JS + Web Components

### Consequences
**Positive**: ['Smaller bundle sizes than React-based solutions', 'Compile-time optimizations eliminate runtime overhead', 'Excellent TypeScript support with first-class integration', 'SvelteUX provides comprehensive desktop-focused components', 'Built-in reactivity without external state management', 'Strong accessibility compliance with SvelteUX', 'Simpler syntax reduces development complexity', 'Good Tauri community adoption and examples']
**Negative**: ['Smaller ecosystem compared to React', 'Less mature for complex enterprise patterns', 'Fewer third-party integrations available', 'Team learning curve if unfamiliar with Svelte']
**Risks**: ['Limited availability of specialized libraries', 'Ecosystem dependency on SvelteUX for complex components', 'Potential migration complexity if switching frameworks later', 'Community size smaller than React ecosystem']

### Linked Requirements
- REQ-0002-INTF-00: Integrated Application Architecture
- REQ-0003-INTF-00: Responsive UI Component System

---

## ADR-0004: UI Component Framework and Architecture: React + TypeScript for Tauri Frontend

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 21:15:59
- **Updated**: 2025-07-23 21:15:59

- **Authors**: Technical Architect

### Context
Prescription requires a modern, maintainable frontend within the Tauri desktop framework that supports component reusability, type safety, dark/light themes, accessibility compliance, and responsive design for different window sizes. The solution must integrate well with Tauri's Rust backend, provide excellent developer experience, and support the complex UI requirements including live markdown editing, real-time search, and chat interfaces. The framework choice will impact long-term maintainability and ecosystem support.

### Decision
Use React with TypeScript as the frontend framework for the Tauri application, paired with a modern component library (Radix UI primitives), CSS-in-JS or utility-first styling (Tailwind CSS), and a custom design system. React provides mature ecosystem support, excellent TypeScript integration, and robust component patterns needed for complex desktop application interfaces.

### Decision Drivers
- TypeScript integration and type safety
- Component ecosystem maturity
- Desktop application UI patterns support
- Tauri integration compatibility
- Developer experience and tooling
- Complex state management needs
- Real-time UI updates (chat, search)
- Accessibility and responsive design support

### Considered Options
- React + TypeScript
- Vue 3 + TypeScript
- Svelte/SvelteKit
- Solid.js
- Vanilla JS + Web Components

### Consequences
**Positive**: ['Mature ecosystem with extensive component libraries', 'Excellent TypeScript support and tooling', 'Strong community and documentation', 'Proven patterns for complex desktop UIs', 'Good Tauri integration examples', 'Extensive accessibility component libraries', 'Rich state management options', 'Strong developer tooling and debugging']
**Negative**: ['Larger bundle size compared to lighter frameworks', 'More complex than simpler alternatives', 'Potential performance overhead for simple interactions', 'Learning curve for developers unfamiliar with React']
**Risks**: ['Bundle size impact on Tauri application startup', 'Over-engineering simple UI components', 'Dependency management complexity', 'Framework version upgrade challenges']

### Linked Requirements
- REQ-0002-INTF-00: Integrated Application Architecture
- REQ-0003-INTF-00: Responsive UI Component System

---

## ADR-0003: Local AI Integration Strategy: Ollama-Based Privacy-Preserving Processing

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 21:13:58
- **Updated**: 2025-07-23 21:13:58

- **Authors**: Technical Architect

### Context
Prescription requires sophisticated AI capabilities (chat, content analysis, embedding generation) while maintaining complete privacy and local processing. Users must be able to leverage AI features without any personal data leaving their machine. The solution must handle multiple AI models for different tasks (general chat, specialized embedding models), provide resilient service integration, and gracefully handle GPU/CUDA errors common in local AI deployments. The integration must work seamlessly within the Tauri desktop application architecture.

### Decision
Integrate with Ollama as the local AI processing engine, using direct HTTP API communication from the Rust backend. Implement a multi-model architecture with specialized models for different tasks (general chat, embedding generation, content analysis). Use circuit breaker patterns for resilience and provide graceful degradation when AI services are unavailable. All AI processing happens entirely locally with no external network dependencies.

### Decision Drivers
- Privacy-first requirement (no external AI calls)
- Multi-model support for specialized tasks
- Resilience to GPU/CUDA errors
- Integration with Tauri Rust backend
- User-friendly model management
- Performance for real-time chat
- Memory efficiency for embedding generation
- Cross-platform compatibility

### Considered Options
- Ollama Integration (HTTP API)
- Local Python AI Server (FastAPI + Transformers)
- Embedded AI Models (Candle/Burn Rust)
- Local OpenAI-Compatible Server (LocalAI)
- Hybrid Local + Optional Cloud

### Consequences
**Positive**: ['Complete privacy with local processing', 'Ollama handles model management and GPU optimization', 'HTTP API provides clean integration boundary', 'Multi-model support for specialized tasks', 'Built-in streaming for real-time chat', 'Active community and model ecosystem', 'Handles CUDA errors and fallbacks automatically']
**Negative**: ['Requires users to install and manage Ollama', 'Dependent on external Ollama service availability', 'Limited to models supported by Ollama', 'Potential memory usage for multiple loaded models']
**Risks**: ['Ollama service unavailability affecting AI features', 'Model compatibility issues with updates', 'Memory constraints with multiple large models', 'Performance variance across different hardware']

### Linked Requirements
- REQ-0002-TECH-00: Local AI Integration

---

## ADR-0002: Data Storage Architecture: SQLite + Filesystem Hybrid Approach

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 21:11:50
- **Updated**: 2025-07-23 21:11:50

- **Authors**: Technical Architect

### Context
Prescription requires efficient local data storage that can handle diverse data types: structured metadata (tags, timestamps, relationships), unstructured content (markdown text), binary data (images, attachments), and vector embeddings for semantic search. The solution must support ACID transactions, full-text search, efficient querying, and maintain data integrity while providing excellent performance for personal knowledge management workloads. As an integrated desktop application, we need a storage approach that works entirely locally without external dependencies.

### Decision
Implement a hybrid storage architecture using SQLite as the primary database for metadata, relationships, search indices, and vector embeddings, combined with filesystem storage for markdown content and media files. SQLite will serve as the single source of truth for all structured data and provide referential integrity, while the filesystem provides efficient access to large text content and binary files.

### Decision Drivers
- Single executable deployment requirement
- Local-first data ownership
- Full-text search capabilities (FTS5)
- Vector embedding storage needs
- ACID transaction requirements
- Cross-platform compatibility
- Backup and portability simplicity
- Performance for large personal datasets

### Considered Options
- Pure SQLite (all data in database)
- Pure Filesystem (JSON/YAML metadata files)
- SQLite + Filesystem Hybrid
- Embedded Key-Value Store (RocksDB/LMDB)
- In-Memory + Filesystem Persistence

### Consequences
**Positive**: ['SQLite provides ACID transactions and referential integrity', 'FTS5 enables powerful full-text search', 'Filesystem storage optimizes large content access', 'Simple backup strategy (copy database + content folder)', 'Excellent cross-platform support', 'No external dependencies', 'Efficient vector storage in BLOB fields']
**Negative**: ['More complex than pure solutions', 'Need to maintain consistency between database and filesystem', 'Requires careful file path management', 'Potential for orphaned files if not managed properly']
**Risks**: ['Database corruption affecting metadata', 'File system permissions issues', 'Synchronization complexity between storage layers', 'Cleanup of orphaned files']

### Linked Requirements
- REQ-0001-TECH-00: Integrated Storage Architecture with Local Database

---

## ADR-0001: Desktop Framework Selection for Cross-Platform Native Application

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-07-23 20:52:01
- **Updated**: 2025-07-23 20:52:01

- **Authors**: System Architect

### Context
Prescription requires a cross-platform desktop framework that supports double-click startup, integrated architecture (no separate backend), privacy-first local data processing, and excellent performance for personal knowledge management. The application needs to work seamlessly on Windows, macOS, and Linux while providing native desktop integration and maintaining a single executable deployment model.

### Decision
Evaluate Tauri, Flutter Desktop, and Electron for the desktop framework, with preference toward Tauri based on its Rust foundation, smaller bundle size, security model, and ability to integrate local AI processing efficiently.

### Decision Drivers
- Double-click startup with single executable
- Cross-platform support (Windows, macOS, Linux)
- Integrated architecture (no separate backend services)
- Local AI processing integration
- Privacy and security requirements
- Performance for large datasets
- Bundle size and memory usage
- Development ecosystem maturity

### Considered Options
- Tauri (Rust + Web Frontend)
- Flutter Desktop (Dart)
- Electron (Node.js + Web Frontend)
- Qt (C++/Python)
- Native per-platform (Swift/Kotlin/C++)

### Consequences
**Positive**: ['Tauri: Smallest bundle size, Rust security model, excellent performance, growing ecosystem', 'Flutter: Mature framework, consistent UI across platforms, good performance', 'Electron: Largest ecosystem, proven track record, extensive tooling']
**Negative**: ['Tauri: Newer ecosystem, less community resources', 'Flutter: Limited desktop-specific features, Dart learning curve', 'Electron: Large bundle size, higher memory usage']
**Risks**: ['Tauri ecosystem maturity for complex desktop features', 'Flutter desktop feature parity with mobile', 'Electron performance with large local datasets']

### Linked Requirements
- REQ-0001-INTF-00: Native Desktop Application Interface
- REQ-0002-INTF-00: Integrated Application Architecture
- REQ-0003-INTF-00: Responsive UI Component System

---

