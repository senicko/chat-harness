ALTER TABLE messages DROP CONSTRAINT messages_status_check;
ALTER TABLE messages ADD CONSTRAINT messages_status_check CHECK (
    (role = 'user' AND status IN ('queued', 'completed')) OR
    (role = 'assistant' AND status IN ('generating', 'completed', 'interrupted', 'failed'))
);

ALTER TABLE messages ADD COLUMN client_request_id uuid;
CREATE UNIQUE INDEX messages_request_idx ON messages (chat_id, client_request_id)
    WHERE client_request_id IS NOT NULL;

ALTER TABLE messages ADD COLUMN position bigint;
WITH ordered AS (
    SELECT id, row_number() OVER (PARTITION BY chat_id ORDER BY id) AS pos
    FROM messages
)
UPDATE messages m SET position = ordered.pos FROM ordered WHERE ordered.id = m.id;
ALTER TABLE messages ALTER COLUMN position SET NOT NULL;
CREATE UNIQUE INDEX messages_position_idx ON messages (chat_id, position);
