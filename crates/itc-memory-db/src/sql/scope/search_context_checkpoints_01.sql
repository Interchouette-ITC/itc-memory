SELECT
    p.slug AS project,
    (
        SELECT repo->>'root_path'
        FROM jsonb_array_elements(COALESCE(c.repository_state->'repositories', '[]'::jsonb)) AS repo
        WHERE $4::text[] IS NULL OR repo->>'root_path' = ANY($4::text[])
        LIMIT 1
    ) AS root_path,
    'checkpoint/' || c.id::text AS path,
    'checkpoint' AS document_kind,
    c.title,
    left(
        concat_ws(
            E'\n',
            c.title,
            NULLIF(c.summary, ''),
            CASE WHEN c.next_steps <> '' THEN 'Next steps: ' || c.next_steps END,
            CASE WHEN c.blockers <> '' THEN 'Blockers: ' || c.blockers END
        ),
        700
    ) AS excerpt,
    c.created_at::text AS last_seen_at,
    'current' AS freshness_status,
    'recent checkpoint match; created_at=' || c.created_at::text || '; freshness=current' AS reason,
    ts_rank(
        to_tsvector('simple', concat_ws(' ', c.title, c.summary, c.next_steps, c.blockers)),
        websearch_to_tsquery('simple', $1)
    ) AS score
FROM checkpoints c
JOIN projects p ON p.id = c.project_id
WHERE p.slug = $2
    AND c.created_at >= now() - interval '30 days'
    AND (
        $4::text[] IS NULL
        OR EXISTS (
            SELECT 1
            FROM jsonb_array_elements(COALESCE(c.repository_state->'repositories', '[]'::jsonb)) AS repo
            WHERE repo->>'root_path' = ANY($4::text[])
        )
    )
    AND to_tsvector('simple', concat_ws(' ', c.title, c.summary, c.next_steps, c.blockers))
        @@ websearch_to_tsquery('simple', $1)
ORDER BY score DESC, c.created_at DESC, c.id
LIMIT $3
