CREATE TEMP TABLE local_model_ids (name TEXT PRIMARY KEY, reference TEXT NOT NULL);

INSERT INTO local_model_ids (name, reference) VALUES
    ('Qwen2.5 0.5B Instruct', 'Qwen/Qwen2.5-0.5B-Instruct-GGUF:Q4_K_M'),
    ('Qwen2.5 1.5B Instruct', 'Qwen/Qwen2.5-1.5B-Instruct-GGUF:Q4_K_M'),
    ('Qwen2.5 3B Instruct', 'Qwen/Qwen2.5-3B-Instruct-GGUF:Q4_K_M'),
    ('Qwen2.5 7B Instruct', 'bartowski/Qwen2.5-7B-Instruct-GGUF:Q4_K_M'),
    ('Qwen2.5 Coder 0.5B Instruct', 'Qwen/Qwen2.5-Coder-0.5B-Instruct-GGUF:Q4_K_M'),
    ('Qwen2.5 Coder 1.5B Instruct', 'Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF:Q4_K_M'),
    ('Qwen2.5 Coder 3B Instruct', 'Qwen/Qwen2.5-Coder-3B-Instruct-GGUF:Q4_K_M'),
    ('Qwen2.5 Coder 7B Instruct', 'Qwen/Qwen2.5-Coder-7B-Instruct-GGUF:Q4_K_M'),
    ('SmolLM2 1.7B Instruct', 'HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF:Q4_K_M'),
    ('Qwen3.5 4B', 'lmstudio-community/Qwen3.5-4B-GGUF:Q4_K_M'),
    ('Qwen3.5 9B', 'lmstudio-community/Qwen3.5-9B-GGUF:Q4_K_M'),
    ('Qwen3.8 27B', 'lmstudio-community/Qwen3.8-27B-GGUF:Q4_K_M'),
    ('Qwen3.6 35B A3B', 'lmstudio-community/Qwen3.6-35B-A3B-GGUF:Q4_K_M'),
    ('Gemma 4 E2B', 'google/gemma-4-E2B-it-qat-q4_0-gguf:IT'),
    ('Gemma 4 E4B', 'google/gemma-4-E4B-it-qat-q4_0-gguf:IT'),
    ('Gemma 4 12B', 'google/gemma-4-12B-it-qat-q4_0-gguf:Q4_0'),
    ('Gemma 4 26B A4B', 'google/gemma-4-26B-A4B-it-qat-q4_0-gguf:IT'),
    ('Gemma 4 31B', 'google/gemma-4-31B-it-qat-q4_0-gguf:IT'),
    ('Bielik 1.5B v3.0 Instruct', 'speakleash/Bielik-1.5B-v3.0-Instruct-GGUF:Q8_0'),
    ('Bielik 4.5B v3.0 Instruct', 'speakleash/Bielik-4.5B-v3.0-Instruct-GGUF:Q8_0'),
    ('Bielik Minitron 7B v3.0 Instruct', 'speakleash/Bielik-Minitron-7B-v3.0-Instruct-GGUF:Q4_K_M'),
    ('Bielik 11B v3.0 Instruct', 'speakleash/Bielik-11B-v3.0-Instruct-GGUF:Q4_K_M');

UPDATE profiles
SET selection = json_set(selection, '$.model', (
    SELECT reference FROM local_model_ids WHERE name = json_extract(selection, '$.model')
))
WHERE json_extract(selection, '$.provider') = 'local'
    AND json_extract(selection, '$.model') IN (SELECT name FROM local_model_ids);

UPDATE extraction_runs
SET model = (SELECT reference FROM local_model_ids WHERE name = extraction_runs.model)
WHERE model IN (SELECT name FROM local_model_ids);

DROP TABLE local_model_ids;
