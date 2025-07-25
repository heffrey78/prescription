# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

**Prescription** is a cross-platform desktop/mobile GUI application for personal knowledge management and journaling. It's designed as a double-click startup native application (not web-based) with privacy-first local AI processing and semantic search capabilities.

### Core Vision
- Native desktop application with double-click startup
- Personal journaling platform with AI-powered insights
- Privacy-first local data processing (no cloud dependencies)
- Cross-platform desktop and mobile support
- Semantic search and knowledge discovery
- Conversational AI interface with local AI processing

## Project Management

This project uses the lifecycle-mcp system for requirements, tasks, and architecture decisions:

- **Requirements**: Use `mcp__lifecycle-mcp__query_entities` with `entity_type: "requirement"` to view project requirements
- **Tasks**: Use `mcp__lifecycle-mcp__query_entities` with `entity_type: "task"` to view implementation tasks  
- **Architecture**: Use `mcp__lifecycle-mcp__query_entities` with `entity_type: "architecture"` to view architectural decisions
- **Documentation**: Use `mcp__lifecycle-mcp__export_project_documentation` to generate comprehensive project docs
- **Diagrams**: Use `mcp__lifecycle-mcp__create_architectural_diagrams` to create system diagrams

## Architecture Requirements

Based on the requirements analysis, the key architectural needs are:

### Application Type
- Native desktop application with double-click startup
- Cross-platform support (Windows, macOS, Linux)
- Modern, responsive user interface
- Future mobile support consideration

### Core Capabilities Required
- Journal entry creation, editing, and management
- Full-text search across content
- Semantic search using vector embeddings
- Conversational AI interface
- Content analysis and insight generation
- Privacy-first local data processing

### Data Requirements
- Local data storage (no cloud dependencies)
- Support for markdown content with rich formatting
- Media file attachment capabilities
- Vector embeddings for semantic search
- Full-text search indexing
- Metadata and relationship management

## Key Requirements Categories

- **Business (BUS)**: Personal knowledge management platform with privacy-first AI
- **Functional (FUNC)**: Entry management, search, AI chat, content analysis
- **Interface (INTF)**: Modern native desktop UI, comprehensive REST API
- **Non-Functional (NFUNC)**: Privacy, performance, reliability, design consistency
- **Technical (TECH)**: Modular storage, local AI, vector search, circuit breakers

## Development Approach

Since this is a new project built from requirements, the development approach should:

1. **Architecture Selection**: Choose appropriate technologies based on requirements
2. **Foundation Building**: Establish core data storage and management systems
3. **Interface Development**: Build user interface that meets usability requirements
4. **AI Integration**: Implement local AI processing capabilities
5. **Feature Implementation**: Build out functionality according to requirement priorities

## Privacy and Security Requirements

- **Local-first**: All personal data remains on user's machine
- **No telemetry**: No analytics or usage data collection
- **Local AI processing**: AI processing happens entirely offline
- **Data ownership**: Users have complete control over their data
- **Optional external features**: Any external connections only with explicit user consent

## Context7 Integration

Use the context7 MCP server for accurate technical documentation:
- `mcp__context7__resolve-library-id` to find library IDs
- `mcp__context7__get-library-docs` for up-to-date documentation

Use context7 to research specific technologies as architectural decisions are made.