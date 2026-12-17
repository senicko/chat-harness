CREATE TABLE defaults_auto_context (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    profile BLOB NOT NULL REFERENCES profiles(id),
    extraction BLOB REFERENCES profiles(id),
    thinking TEXT NOT NULL DEFAULT 'auto'
        CHECK (thinking IN ('auto', 'off', 'low', 'medium', 'high')),
    context_size INTEGER
        CHECK (context_size IS NULL OR context_size IN (8192, 16384, 32768, 65536, 131072))
);

INSERT INTO defaults_auto_context (singleton, profile, extraction, thinking, context_size)
SELECT singleton, profile, extraction, thinking, NULL FROM defaults;

DROP TABLE defaults;

ALTER TABLE defaults_auto_context RENAME TO defaults;
