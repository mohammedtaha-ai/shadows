CREATE TABLE mockup_revision (
    project_id TEXT NOT NULL REFERENCES project(id),
    mockup_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    screen_id TEXT NOT NULL,
    screen_revision INTEGER NOT NULL CHECK (screen_revision > 0),
    design_thread_id TEXT NOT NULL REFERENCES planning_thread(id),
    created_at TEXT NOT NULL,
    approved_at TEXT,
    manifest TEXT NOT NULL CHECK (json_valid(manifest)),
    PRIMARY KEY (project_id, mockup_id, revision),
    UNIQUE (project_id, screen_id, revision)
) STRICT;
