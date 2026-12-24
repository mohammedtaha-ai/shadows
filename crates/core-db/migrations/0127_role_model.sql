-- Which model a role starts on: for one project, or for every project without its own row
-- (`project_id` is then NULL). No row leaves the choice where it was.
CREATE TABLE role_model (
    project_id TEXT NULL REFERENCES project(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('planner', 'designer', 'executor')),
    harness_kind TEXT NOT NULL,
    model TEXT NOT NULL,
    effort TEXT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX role_model_one ON role_model (COALESCE(project_id, ''), role);
