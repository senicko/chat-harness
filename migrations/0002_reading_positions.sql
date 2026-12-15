CREATE TABLE reading_positions (
    document_id BLOB PRIMARY KEY NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page INTEGER NOT NULL CHECK (page >= 1),
    page_offset REAL NOT NULL CHECK (page_offset >= 0 AND page_offset <= 1)
);
