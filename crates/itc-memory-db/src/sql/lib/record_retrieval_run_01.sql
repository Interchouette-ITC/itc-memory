INSERT INTO retrieval_runs (
    id,
    project_id,
    command_kind,
    query,
    result_count,
    latency_us,
    metadata
)
VALUES (
    $1,
    (SELECT id FROM projects WHERE slug = $2),
    $3,
    $4,
    $5,
    $6,
    $7
)
