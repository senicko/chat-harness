CREATE TABLE chats (
    id uuid PRIMARY KEY,
    title text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE messages (
    id uuid PRIMARY KEY,
    chat_id uuid NOT NULL REFERENCES chats (id) ON DELETE CASCADE,
    role text NOT NULL CHECK (role IN ('user', 'assistant')),
    content text NOT NULL,
    status text NOT NULL CHECK (status IN ('generating', 'completed', 'failed')),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX messages_chat_id_id_idx ON messages (chat_id, id);

CREATE UNIQUE INDEX messages_one_generating_per_chat_idx ON messages (chat_id)
    WHERE status = 'generating';
