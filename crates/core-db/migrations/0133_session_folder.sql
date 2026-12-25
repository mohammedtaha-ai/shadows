-- A folder a Claude Code session opened in, with when each thing the person allowed there for good
-- was first seen: a JSON object from the SHA-256 of a rule to a time. `project_id` is NULL for an
-- AYLUL agent's home.
CREATE TABLE session_folder (
    folder TEXT PRIMARY KEY,
    project_id TEXT NULL REFERENCES project(id) ON DELETE CASCADE,
    permissions_seen TEXT NOT NULL CHECK (json_valid(permissions_seen))
);
CREATE INDEX idx_session_folder_project ON session_folder(project_id);
