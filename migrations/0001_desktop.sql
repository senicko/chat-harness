CREATE TABLE profiles (
    id BLOB PRIMARY KEY NOT NULL,
    selection TEXT NOT NULL,
    credential BLOB
);
CREATE TABLE defaults (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    profile BLOB NOT NULL REFERENCES profiles(id)
);
CREATE TABLE chats (
    id BLOB PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    profile BLOB NOT NULL REFERENCES profiles(id)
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
