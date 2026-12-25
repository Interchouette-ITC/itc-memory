SELECT
    p.slug AS project,
    l.root_path,
    'decision/' || d.id::text AS path,
    'decision' AS document_kind,
    d.title,
    left(d.title || E'\n' || d.rationale, 700) AS excerpt,
    d.decided_at::text AS last_seen_at,
    'current' AS freshness_status,
    'active decision match; status=' || d.status
        || CASE WHEN s.path IS NOT NULL THEN '; source=' || s.path ELSE '' END
        || '; freshness=current' AS reason,
    ts_rank(
        to_tsvector('simple', d.title || ' ' || d.rationale),
        websearch_to_tsquery('simple', $1)
    ) AS score
FROM decisions d
JOIN projects p ON p.id = d.project_id
LEFT JOIN source_documents s ON s.id = d.source_document_id
LEFT JOIN repository_locations l ON l.id = s.repository_location_id
LEFT JOIN document_revisions v ON v.source_document_id = s.id AND v.is_current
WHERE p.slug = $2
    AND d.superseded_by_id IS NULL
    AND d.status = 'validated'
    AND (
        d.source_document_id IS NULL
        OR (s.freshness_status = 'current' AND d.source_revision_id IS NOT DISTINCT FROM v.id)
    )
    AND (
        $4::text[] IS NULL
        OR (
            d.source_document_id IS NOT NULL
            AND EXISTS (
                SELECT 1
                FROM unnest($4::text[]) AS allowed(root_path)
                WHERE l.root_path = allowed.root_path
            )
        )
    )
    AND to_tsvector('simple', d.title || ' ' || d.rationale) @@ websearch_to_tsquery('simple', $1)
ORDER BY score DESC, d.decided_at DESC, d.id
LIMIT $3
