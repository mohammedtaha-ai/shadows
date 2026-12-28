-- The design is written before the map and the roadmap exist, so an element's part is
-- optional; business flows and technologies are elements too; the person approves a revision.
CREATE TABLE design_elements_next (
    project_id TEXT NOT NULL,
    element_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision >= 1),
    kind TEXT NOT NULL CHECK (kind IN ('table', 'screen', 'flow', 'technology')),
    name TEXT NOT NULL,
    part_id TEXT,
    outcomes_json TEXT NOT NULL CHECK (json_valid(outcomes_json)),
    content_json TEXT NOT NULL CHECK (json_valid(content_json)),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
    written_by TEXT NOT NULL,
    created_at TEXT NOT NULL,
    approved_at TEXT,
    approved_by_json TEXT CHECK (approved_by_json IS NULL OR json_valid(approved_by_json)),
    PRIMARY KEY (project_id, element_id, revision)
);
INSERT INTO design_elements_next (
    project_id, element_id, revision, kind, name, part_id, outcomes_json, content_json,
    deleted, written_by, created_at)
SELECT project_id, element_id, revision, kind, name, part_id, outcomes_json, content_json,
       deleted, written_by, created_at
  FROM design_elements;
DROP TABLE design_elements;
ALTER TABLE design_elements_next RENAME TO design_elements;
