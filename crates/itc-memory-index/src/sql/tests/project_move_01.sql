SELECT p.id,d.id FROM projects p
JOIN source_documents d ON d.project_id=p.id
JOIN repository_locations l ON l.id=d.repository_location_id
WHERE p.slug=$1 AND l.root_path=$2 AND d.path='Cargo.toml'
