CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA public;

CREATE INDEX IF NOT EXISTS source_documents_path_trgm_idx
    ON source_documents USING GIN (path public.gin_trgm_ops);

CREATE INDEX IF NOT EXISTS source_documents_title_trgm_idx
    ON source_documents USING GIN (title public.gin_trgm_ops)
    WHERE title IS NOT NULL;

CREATE INDEX IF NOT EXISTS code_symbols_name_trgm_idx
    ON code_symbols USING GIN (name public.gin_trgm_ops);

CREATE INDEX IF NOT EXISTS code_symbols_qualified_name_trgm_idx
    ON code_symbols USING GIN (qualified_name public.gin_trgm_ops);
