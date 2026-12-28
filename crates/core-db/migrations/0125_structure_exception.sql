-- Where a project may break its structure: a file or a folder, the layer it may
-- use, and why. An agent asks; only the person grants.
CREATE TABLE structure_exception (
    id          TEXT PRIMARY KEY,
    project_id  TEXT NOT NULL REFERENCES project(id) ON DELETE RESTRICT,
    ordinal     INTEGER NOT NULL CHECK (ordinal >= 1),
    path        TEXT NOT NULL CHECK (length(path) > 0),
    -- `kind.layer`, as `may_use` names one.
    to_layer    TEXT NOT NULL,
    reason      TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    state       TEXT NOT NULL CHECK (state IN ('asked', 'granted', 'declined', 'withdrawn')),
    -- 'you' for the person's own.
    asked_by    TEXT NOT NULL,
    created_at  TEXT NOT NULL,
    answered_at TEXT NULL,
    UNIQUE (project_id, ordinal)
);
CREATE UNIQUE INDEX structure_exception_live ON structure_exception(project_id, path, to_layer)
    WHERE state IN ('asked', 'granted');
