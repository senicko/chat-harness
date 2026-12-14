ALTER TABLE messages ADD COLUMN parts jsonb NOT NULL DEFAULT '[]';
