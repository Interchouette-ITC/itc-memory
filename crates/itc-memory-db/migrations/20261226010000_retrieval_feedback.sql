CREATE TABLE retrieval_runs (
    id UUID PRIMARY KEY,
    project_id UUID REFERENCES projects(id) ON DELETE SET NULL,
    command_kind TEXT NOT NULL CHECK (
        command_kind IN ('search', 'search_files', 'search_code', 'context_build')
    ),
    query TEXT NOT NULL,
    result_count INTEGER NOT NULL CHECK (result_count >= 0),
    latency_us BIGINT NOT NULL CHECK (latency_us >= 0),
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX retrieval_runs_created_idx
    ON retrieval_runs (created_at DESC);

CREATE INDEX retrieval_runs_project_created_idx
    ON retrieval_runs (project_id, created_at DESC);

CREATE TABLE retrieval_feedback (
    id UUID PRIMARY KEY,
    retrieval_id UUID NOT NULL REFERENCES retrieval_runs(id) ON DELETE CASCADE,
    vote TEXT NOT NULL CHECK (vote IN ('up', 'down')),
    note TEXT,
    source TEXT NOT NULL DEFAULT 'explicit' CHECK (source IN ('explicit', 'piggyback')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX retrieval_feedback_retrieval_idx
    ON retrieval_feedback (retrieval_id, created_at DESC);
