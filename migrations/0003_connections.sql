CREATE TABLE connections (
    id BLOB PRIMARY KEY NOT NULL,
    provider TEXT NOT NULL CHECK (provider IN ('custom', 'openai', 'anthropic')),
    endpoint TEXT NOT NULL,
    credential BLOB
);

ALTER TABLE profiles ADD COLUMN connection BLOB REFERENCES connections(id);
ALTER TABLE profiles ADD COLUMN pinned INTEGER NOT NULL DEFAULT 1;

UPDATE profiles SET pinned = listed;
UPDATE profiles SET listed = 1 WHERE json_extract(selection, '$.provider') = 'local';

INSERT INTO connections (id, provider, endpoint, credential)
SELECT id, json_extract(selection, '$.provider'), json_extract(selection, '$.endpoint'), credential
FROM profiles
WHERE listed = 1 AND json_extract(selection, '$.provider') <> 'local';

UPDATE profiles SET connection = id
WHERE listed = 1 AND json_extract(selection, '$.provider') <> 'local';
