-- The library of project structures: each one's versions, the version a project uses, and what
-- a Planner proposed. `version` is one number across every structure, because turns, map cards
-- and map versions already record the standards they were made under as one integer.
CREATE TABLE structure (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    about TEXT NOT NULL,
    shipped INTEGER NOT NULL CHECK (shipped IN (0,1)),
    archived_at TEXT NULL,
    created_at TEXT NOT NULL
);
CREATE TABLE structure_version (
    version INTEGER PRIMARY KEY,
    structure_id TEXT NOT NULL REFERENCES structure(id) ON DELETE RESTRICT,
    number INTEGER NOT NULL CHECK (number >= 1),
    note TEXT NOT NULL,
    content_json TEXT NOT NULL CHECK (json_valid(content_json)),
    -- The version this one was written from, when it began as a copy of another structure.
    made_from INTEGER NULL REFERENCES structure_version(version),
    created_at TEXT NOT NULL,
    UNIQUE (structure_id, number)
);
-- A project without a row uses the newest shipped Full.
CREATE TABLE project_structure (
    project_id TEXT PRIMARY KEY REFERENCES project(id) ON DELETE RESTRICT,
    version INTEGER NOT NULL REFERENCES structure_version(version),
    enforce TEXT NOT NULL CHECK (enforce IN ('refuse','warn')),
    chosen_at TEXT NOT NULL
);
CREATE TABLE structure_proposal (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id) ON DELETE RESTRICT,
    seq INTEGER NOT NULL,
    thread_id TEXT NOT NULL REFERENCES planning_thread(id) ON DELETE RESTRICT,
    operation_id TEXT NOT NULL REFERENCES operation(id) ON DELETE RESTRICT,
    entry_id TEXT NOT NULL REFERENCES thread_entry(id) ON DELETE RESTRICT,
    payload_json TEXT NOT NULL CHECK (json_valid(payload_json)),
    status TEXT NOT NULL CHECK (status IN ('Pending','Approved','Declined','Superseded')),
    made_version INTEGER NULL REFERENCES structure_version(version),
    created_at TEXT NOT NULL,
    answered_at TEXT NULL,
    UNIQUE (project_id, seq)
);
