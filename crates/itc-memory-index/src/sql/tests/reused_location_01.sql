SELECT p.slug, l.is_present, count(d.id) FILTER (WHERE d.is_current)
FROM repository_locations l
JOIN repositories r ON r.id=l.repository_id
JOIN projects p ON p.id=r.project_id
LEFT JOIN source_documents d ON d.repository_location_id=l.id
WHERE l.root_path=$1
GROUP BY p.slug,l.is_present
ORDER BY p.slug
