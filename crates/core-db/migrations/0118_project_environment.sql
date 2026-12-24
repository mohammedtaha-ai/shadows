-- What a project needs to run: variables, the names of its secrets, setup scripts, commands.
-- One document with a revision: its parts are read and saved together. Secret values are in
-- `secret_env`, under the scope `project/<id>`.
CREATE TABLE project_environment (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES project(id),
    revision INTEGER NOT NULL,
    content_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    -- The digest of the setup script that last ended well here. An executor waits for the
    -- saved script when it is another one.
    setup_done TEXT
);

-- The processes this daemon started from an environment. A row that outlives its daemon names
-- a process the next one ends, after it proved it is the same process.
CREATE TABLE environment_process (
    project_id TEXT NOT NULL REFERENCES project(id),
    command_id TEXT NOT NULL,
    pid INTEGER NOT NULL,
    process_started INTEGER NOT NULL,
    executable TEXT NOT NULL,
    PRIMARY KEY (project_id, command_id)
);
