-- Which of Shadows' ready add-ons a project switched on, for which roles, with which settings.
-- The add-ons themselves are data in the program; no row means off.
CREATE TABLE project_add_on (
    project_id TEXT NOT NULL REFERENCES project(id),
    add_on_id TEXT NOT NULL,
    roles_json TEXT NOT NULL,
    settings_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (project_id, add_on_id)
);
