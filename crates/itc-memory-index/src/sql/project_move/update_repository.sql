UPDATE repositories SET canonical_remote=$2,display_name=$3,last_verified_at=now() WHERE id=$1
