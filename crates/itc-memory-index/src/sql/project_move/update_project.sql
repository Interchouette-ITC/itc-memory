UPDATE projects SET slug=$2,display_name=$3,updated_at=now() WHERE id=$1
