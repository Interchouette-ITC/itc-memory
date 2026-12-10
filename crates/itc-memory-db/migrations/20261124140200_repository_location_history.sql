ALTER TABLE repository_locations DROP CONSTRAINT repository_locations_machine_name_root_path_key;
ALTER TABLE repository_locations ADD CONSTRAINT repository_locations_machine_root_repository_key
    UNIQUE (machine_name, root_path, repository_id);
