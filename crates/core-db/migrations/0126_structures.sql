-- The structures a project can be built by. A shipped version is written once, at a start, and
-- never rewritten, so a project on an old one keeps it.
CREATE TABLE structure (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    about TEXT NOT NULL
);

CREATE TABLE structure_version (
    structure_id TEXT NOT NULL REFERENCES structure(id) ON DELETE RESTRICT,
    number INTEGER NOT NULL CHECK (number >= 1),
    -- One line about what this version is, for the person who decides to move to it.
    note TEXT NOT NULL,
    content_json TEXT NOT NULL CHECK (json_valid(content_json)),
    created_at TEXT NOT NULL,
    PRIMARY KEY (structure_id, number)
);

-- The version a project uses. No row: the newest version of `full`.
CREATE TABLE project_structure (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES project(id) ON DELETE RESTRICT,
    structure_id TEXT NOT NULL,
    number INTEGER NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (structure_id, number) REFERENCES structure_version(structure_id, number)
);

-- The person's word that a file or a folder may use a layer its own layer may not.
CREATE TABLE structure_exception (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES project(id) ON DELETE RESTRICT,
    number INTEGER NOT NULL CHECK (number >= 1),
    path TEXT NOT NULL,
    to_kind TEXT NOT NULL,
    to_layer TEXT NOT NULL,
    reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    granted_by TEXT NOT NULL,
    -- How it ends: the last day it holds, or a condition in the person's words, or neither.
    last_day TEXT NULL,
    ends_when TEXT NULL,
    created_at TEXT NOT NULL,
    withdrawn_at TEXT NULL,
    UNIQUE (project_id, number),
    CHECK (last_day IS NULL OR ends_when IS NULL)
);

-- Which structure a recorded version number belongs to. Every row from before had `full`, the
-- only one there was.
ALTER TABLE agent_invocation ADD COLUMN standards_structure TEXT NOT NULL DEFAULT 'full';
ALTER TABLE design_vision_proposal ADD COLUMN standards_structure TEXT NOT NULL DEFAULT 'full';
ALTER TABLE design_map_proposal ADD COLUMN standards_structure TEXT NOT NULL DEFAULT 'full';
ALTER TABLE design_map_version ADD COLUMN standards_structure TEXT NOT NULL DEFAULT 'full';

-- The exceptions a turn's session was told of, a JSON list of their ids. NULL: none.
ALTER TABLE agent_invocation ADD COLUMN standards_exceptions TEXT NULL
    CHECK (standards_exceptions IS NULL OR json_valid(standards_exceptions));
