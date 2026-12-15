CREATE TABLE profiles (
    id BLOB PRIMARY KEY NOT NULL,
    selection TEXT NOT NULL,
    credential BLOB,
    listed INTEGER NOT NULL DEFAULT 1
);
CREATE UNIQUE INDEX listed_models ON profiles (
    json_extract(selection, '$.endpoint'), json_extract(selection, '$.model')
) WHERE listed = 1;

CREATE TABLE defaults (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    profile BLOB NOT NULL REFERENCES profiles(id),
    extraction BLOB REFERENCES profiles(id),
    thinking TEXT NOT NULL DEFAULT 'auto'
        CHECK (thinking IN ('auto', 'off', 'low', 'medium', 'high')),
    context_size INTEGER NOT NULL DEFAULT 8192
        CHECK (context_size IN (8192, 16384, 32768, 65536, 131072))
);

CREATE TABLE chats (
    id BLOB PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    profile BLOB NOT NULL REFERENCES profiles(id),
    archived_at INTEGER
);

CREATE TABLE messages (
    position INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    chat_id BLOB NOT NULL REFERENCES chats(id),
    client_request_id BLOB,
    role TEXT NOT NULL CHECK (role IN ('user','assistant')),
    content TEXT NOT NULL,
    reasoning TEXT NOT NULL DEFAULT '',
    parts TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL CHECK (status IN ('queued','generating','interrupted','failed','completed')),
    UNIQUE(chat_id,client_request_id)
);
CREATE UNIQUE INDEX one_active_reply ON messages(chat_id) WHERE status = 'generating';
CREATE INDEX chat_history ON messages(chat_id,position);

CREATE TABLE documents (
    id BLOB PRIMARY KEY NOT NULL,
    sha256 TEXT NOT NULL UNIQUE CHECK (length(sha256) = 64),
    size INTEGER NOT NULL,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    title TEXT
);

CREATE TABLE chat_attachments (
    id BLOB PRIMARY KEY NOT NULL,
    chat_id BLOB NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    document_id BLOB NOT NULL REFERENCES documents(id),
    UNIQUE (chat_id, document_id)
);
CREATE INDEX attachment_documents ON chat_attachments(document_id);

CREATE TABLE document_indexes (
    document_id BLOB PRIMARY KEY NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    state TEXT NOT NULL CHECK (
        state IN ('queued', 'downloading', 'reading', 'embedding', 'extracting', 'ready', 'failed')
    ),
    done INTEGER NOT NULL DEFAULT 0,
    total INTEGER NOT NULL DEFAULT 0,
    message TEXT
);

CREATE TABLE chunks (
    id INTEGER PRIMARY KEY,
    document_id BLOB NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    first_page INTEGER NOT NULL,
    last_page INTEGER NOT NULL,
    text TEXT NOT NULL,
    UNIQUE (document_id, ordinal)
);

CREATE VIRTUAL TABLE chunk_search USING fts5(
    text,
    content = 'chunks',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER chunk_search_insert AFTER INSERT ON chunks BEGIN
    INSERT INTO chunk_search (rowid, text) VALUES (new.id, new.text);
END;

CREATE TRIGGER chunk_search_delete AFTER DELETE ON chunks BEGIN
    INSERT INTO chunk_search (chunk_search, rowid, text) VALUES ('delete', old.id, old.text);
END;

CREATE TABLE chunk_embeddings (
    chunk_id INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
    model TEXT NOT NULL,
    embedding BLOB NOT NULL
);

CREATE TABLE extraction_runs (
    id BLOB PRIMARY KEY NOT NULL,
    document_id BLOB NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    model TEXT NOT NULL,
    prompt_version INTEGER NOT NULL,
    started_at INTEGER NOT NULL,
    completed_at INTEGER
);
CREATE INDEX extraction_runs_by_document ON extraction_runs(document_id);

CREATE TABLE extracted_chunks (
    run_id BLOB NOT NULL REFERENCES extraction_runs(id) ON DELETE CASCADE,
    chunk_id INTEGER NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
    PRIMARY KEY (run_id, chunk_id)
);

CREATE TABLE subject_entities (
    id INTEGER PRIMARY KEY,
    run_id BLOB NOT NULL REFERENCES extraction_runs(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    UNIQUE (run_id, key)
);

CREATE TABLE subject_mentions (
    entity_id INTEGER NOT NULL REFERENCES subject_entities(id) ON DELETE CASCADE,
    chunk_id INTEGER NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
    PRIMARY KEY (entity_id, chunk_id)
);
CREATE INDEX subject_mentions_by_chunk ON subject_mentions(chunk_id);

CREATE TABLE subject_facts (
    id INTEGER PRIMARY KEY,
    run_id BLOB NOT NULL REFERENCES extraction_runs(id) ON DELETE CASCADE,
    subject_id INTEGER NOT NULL REFERENCES subject_entities(id) ON DELETE CASCADE,
    predicate TEXT NOT NULL,
    object_id INTEGER REFERENCES subject_entities(id) ON DELETE CASCADE,
    object TEXT NOT NULL,
    chunk_id INTEGER NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
    confidence REAL NOT NULL CHECK (confidence BETWEEN 0 AND 1)
);
CREATE INDEX subject_facts_by_chunk ON subject_facts(chunk_id);

CREATE INDEX extracted_chunks_by_chunk ON extracted_chunks(chunk_id);
CREATE INDEX subject_facts_by_run ON subject_facts(run_id);
CREATE INDEX subject_facts_by_subject ON subject_facts(subject_id);
CREATE INDEX subject_facts_by_object ON subject_facts(object_id);
