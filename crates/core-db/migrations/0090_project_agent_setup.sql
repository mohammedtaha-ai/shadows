CREATE TABLE project_agent_setup (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES project(id),
    status TEXT NOT NULL CHECK (status IN ('installed', 'skipped', 'conflict'))
) STRICT;
