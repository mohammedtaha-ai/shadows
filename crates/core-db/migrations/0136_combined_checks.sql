-- The person took a result although checks did not pass on it: which checks, why and when. It
-- stays when the work is undone or deleted.
ALTER TABLE workspace ADD COLUMN accepted_over_json TEXT NULL
    CHECK (accepted_over_json IS NULL OR json_valid(accepted_over_json));

-- One run of the checks of the works a prepared result takes, on their files together. A check's
-- own row belongs to its attempt and says what it came to there; this says what it came to here.
CREATE TABLE combined_check_run (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES project(id),
    -- The project's runs in the order they began: a work's newest one is what stands.
    number INTEGER NOT NULL,
    prepared_id TEXT NOT NULL REFERENCES workspace_move(id),
    commit_sha TEXT NOT NULL,
    tree TEXT NOT NULL,
    -- NULL until every check ended, and for good when Shadows stopped before that.
    checks_json TEXT NULL CHECK (checks_json IS NULL OR json_valid(checks_json)),
    started_at TEXT NOT NULL,
    finished_at TEXT NULL,
    UNIQUE (project_id, number)
);

CREATE TABLE combined_check_work (
    run_id TEXT NOT NULL REFERENCES combined_check_run(id) ON DELETE CASCADE,
    workspace_id TEXT NOT NULL REFERENCES workspace(id),
    PRIMARY KEY (run_id, workspace_id)
);

CREATE INDEX combined_check_work_of ON combined_check_work (workspace_id);
