SELECT EXISTS(SELECT 1 FROM projects WHERE slug=$4 AND id<>$1)
    OR EXISTS(SELECT 1 FROM repositories WHERE canonical_remote=$5 AND id<>$2)
    OR EXISTS(SELECT 1 FROM repository_locations
              WHERE machine_name=$6 AND root_path=$7 AND id<>$3
                AND (is_present OR repository_id=$2))
