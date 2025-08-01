//! Database schema definitions for Prescription

/// Initial database schema - entries table without folder_id for compatibility
pub const INITIAL_SCHEMA: &str = r#"
-- Entries table: stores journal entries and content metadata (without folder support initially)
CREATE TABLE IF NOT EXISTS entries (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    content_path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    word_count INTEGER DEFAULT 0,
    character_count INTEGER DEFAULT 0,
    is_archived BOOLEAN DEFAULT FALSE,
    is_deleted BOOLEAN DEFAULT FALSE
);

-- Tags table: hierarchical tag system
CREATE TABLE IF NOT EXISTS tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    parent_id TEXT REFERENCES tags(id) ON DELETE SET NULL,
    color TEXT DEFAULT '#6b7280',
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Entry tags junction table
CREATE TABLE IF NOT EXISTS entry_tags (
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (entry_id, tag_id)
);

-- Embeddings table: stores vector embeddings for semantic search
CREATE TABLE IF NOT EXISTS embeddings (
    id TEXT PRIMARY KEY,
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    model_name TEXT NOT NULL,
    embedding_type TEXT NOT NULL,
    embedding BLOB NOT NULL,
    dimensions INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Entry metadata table: stores additional metadata for entries
CREATE TABLE IF NOT EXISTS entry_metadata (
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    value_type TEXT NOT NULL,
    PRIMARY KEY (entry_id, key)
);

-- Basic indexes
CREATE INDEX IF NOT EXISTS idx_entries_created_at ON entries(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_entries_updated_at ON entries(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_tags_name ON tags(name);
CREATE INDEX IF NOT EXISTS idx_embeddings_entry_id ON embeddings(entry_id);
CREATE INDEX IF NOT EXISTS idx_embeddings_model_type ON embeddings(model_name, embedding_type);
CREATE INDEX IF NOT EXISTS idx_entry_metadata_entry_id ON entry_metadata(entry_id);

-- Triggers to maintain updated_at timestamp
CREATE TRIGGER IF NOT EXISTS update_entries_timestamp 
    AFTER UPDATE ON entries
    FOR EACH ROW
    BEGIN
        UPDATE entries SET updated_at = CURRENT_TIMESTAMP WHERE id = NEW.id;
    END;
"#;

/// Vector search helper functions (to be implemented with sqlite-vec extension)
pub const VECTOR_FUNCTIONS: &str = r#"
-- Placeholder for vector similarity functions
-- These will be implemented when sqlite-vec extension is integrated

-- Cosine similarity function (placeholder)
-- CREATE FUNCTION cosine_similarity(a BLOB, b BLOB) RETURNS REAL;

-- Euclidean distance function (placeholder)  
-- CREATE FUNCTION euclidean_distance(a BLOB, b BLOB) RETURNS REAL;

-- Vector search function (placeholder)
-- CREATE FUNCTION vector_search(query_embedding BLOB, limit INTEGER) RETURNS TABLE;
"#;

/// Migration to add is_favorite column to entries table
pub const ADD_FAVORITE_COLUMN: &str = r#"
-- Add is_favorite column to entries table
ALTER TABLE entries ADD COLUMN is_favorite BOOLEAN DEFAULT FALSE;

-- Create index for favorite entries
CREATE INDEX IF NOT EXISTS idx_entries_is_favorite ON entries(is_favorite, updated_at DESC);
"#;

/// Migration to add folder support to existing databases
pub const ADD_FOLDER_SUPPORT: &str = r#"
-- Create folders table if it doesn't exist
CREATE TABLE IF NOT EXISTS folders (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    parent_id TEXT REFERENCES folders(id) ON DELETE CASCADE,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(name, parent_id)
);

-- Create indexes for folders
CREATE INDEX IF NOT EXISTS idx_folders_parent_id ON folders(parent_id);
CREATE INDEX IF NOT EXISTS idx_folders_name ON folders(name);

-- Create trigger for folder timestamp updates
CREATE TRIGGER IF NOT EXISTS update_folders_timestamp 
    AFTER UPDATE ON folders
    FOR EACH ROW
    BEGIN
        UPDATE folders SET updated_at = CURRENT_TIMESTAMP WHERE id = NEW.id;
    END;
"#;

/// Migration to add folder_id column to entries table
pub const ADD_FOLDER_ID_COLUMN: &str = r#"
-- Add folder_id column to entries table
ALTER TABLE entries ADD COLUMN folder_id TEXT REFERENCES folders(id) ON DELETE SET NULL;

-- Create index for folder_id
CREATE INDEX IF NOT EXISTS idx_entries_folder_id ON entries(folder_id);
"#;