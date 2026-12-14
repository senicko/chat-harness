UPDATE profiles SET listed = 0
WHERE id IN (
    SELECT id FROM (
        SELECT id, row_number() OVER (
            PARTITION BY json_extract(selection, '$.endpoint'), json_extract(selection, '$.model')
            ORDER BY (id = (SELECT profile FROM defaults)) DESC, rowid DESC
        ) AS position
        FROM profiles WHERE listed = 1
    ) WHERE position > 1
);

CREATE UNIQUE INDEX listed_models ON profiles (
    json_extract(selection, '$.endpoint'), json_extract(selection, '$.model')
) WHERE listed = 1;
