UPDATE repository_locations SET root_path=$2,git_dir_path=$3,is_present=true,last_seen_at=now() WHERE id=$1
