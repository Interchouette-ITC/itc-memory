SELECT p.id,r.id,l.id,r.canonical_remote,
    (SELECT count(*) FROM repositories other WHERE other.project_id=p.id)
FROM projects p JOIN repositories r ON r.project_id=p.id
JOIN repository_locations l ON l.repository_id=r.id
WHERE p.slug=$1 AND l.root_path=$2 AND l.machine_name=$3
FOR UPDATE OF p,r,l
