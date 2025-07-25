//! Database schema definitions for Prescription

/// Initial database schema
pub const INITIAL_SCHEMA: &str = r#"
-- Entries table: stores journal entries and content metadata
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

-- Vector embeddings table: stores semantic embeddings for entries
CREATE TABLE IF NOT EXISTS embeddings (
    id TEXT PRIMARY KEY,
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    model_name TEXT NOT NULL,
    embedding_type TEXT NOT NULL, -- 'full', 'summary', 'title'
    embedding BLOB NOT NULL,
    dimensions INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(entry_id, model_name, embedding_type)
);

-- Metadata table: flexible key-value metadata storage
CREATE TABLE IF NOT EXISTS entry_metadata (
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    value_type TEXT NOT NULL DEFAULT 'string', -- 'string', 'number', 'boolean', 'json'
    PRIMARY KEY (entry_id, key)
);

-- Full-text search virtual table
CREATE VIRTUAL TABLE IF NOT EXISTS entries_fts USING fts5(
    title,
    content,
    content=entries,
    content_rowid=rowid
);

-- Search index for entries
CREATE INDEX IF NOT EXISTS idx_entries_created_at ON entries(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_entries_updated_at ON entries(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_entries_archived ON entries(is_archived);
CREATE INDEX IF NOT EXISTS idx_entries_deleted ON entries(is_deleted);
CREATE INDEX IF NOT EXISTS idx_entries_content_hash ON entries(content_hash);

-- Search index for embeddings
CREATE INDEX IF NOT EXISTS idx_embeddings_entry_id ON embeddings(entry_id);
CREATE INDEX IF NOT EXISTS idx_embeddings_model_type ON embeddings(model_name, embedding_type);

-- Search index for tags
CREATE INDEX IF NOT EXISTS idx_tags_name ON tags(name);
CREATE INDEX IF NOT EXISTS idx_tags_parent ON tags(parent_id);

-- Triggers to maintain updated_at timestamp
CREATE TRIGGER IF NOT EXISTS update_entries_timestamp 
    AFTER UPDATE ON entries
    FOR EACH ROW
    BEGIN
        UPDATE entries SET updated_at = CURRENT_TIMESTAMP WHERE id = NEW.id;
    END;

-- Triggers to maintain FTS index
CREATE TRIGGER IF NOT EXISTS entries_fts_insert
    AFTER INSERT ON entries
    BEGIN
        INSERT INTO entries_fts(rowid, title, content) 
        VALUES (NEW.rowid, NEW.title, 
                COALESCE((SELECT content FROM read_content(NEW.content_path)), ''));
    END;

CREATE TRIGGER IF NOT EXISTS entries_fts_update
    AFTER UPDATE ON entries
    BEGIN
        UPDATE entries_fts 
        SET title = NEW.title,
            content = COALESCE((SELECT content FROM read_content(NEW.content_path)), '')
        WHERE rowid = NEW.rowid;
    END;

CREATE TRIGGER IF NOT EXISTS entries_fts_delete
    AFTER DELETE ON entries
    BEGIN
        DELETE FROM entries_fts WHERE rowid = OLD.rowid;
    END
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