-- Each write is a new version. Several unapproved versions side by side are directions the
-- person compares; the one approved last is the project's identity.
CREATE TABLE design_identity (
    project_id TEXT NOT NULL REFERENCES project(id),
    version INTEGER NOT NULL CHECK (version >= 1),
    label TEXT NOT NULL,
    content_json TEXT NOT NULL CHECK (json_valid(content_json)),
    written_by TEXT NOT NULL,
    created_at TEXT NOT NULL,
    approved_at TEXT,
    approved_by_json TEXT CHECK (approved_by_json IS NULL OR json_valid(approved_by_json)),
    PRIMARY KEY (project_id, version)
) STRICT;
