-- Where an attempt works: its work's own folder and branch, or, when NULL, the folder the person
-- keeps the project in. Every attempt from before had only the second.
ALTER TABLE run_attempts ADD COLUMN workspace_id TEXT NULL REFERENCES workspace(id);

-- The mode the attempt started in, which no later setting changes, and what that mode was set for.
-- `mode_from` is NULL for an attempt from before there were modes.
ALTER TABLE run_attempts ADD COLUMN mode TEXT NOT NULL DEFAULT 'direct'
    CHECK (mode IN ('isolated','autonomous','direct'));
ALTER TABLE run_attempts ADD COLUMN mode_from TEXT NULL
    CHECK (mode_from IN ('default','project','role','work'));

-- The files inside the task's writes that held uncommitted work of the person at the Start, a JSON
-- list: an attempt with a folder of its own does not see that work. NULL when there was none.
ALTER TABLE run_attempts ADD COLUMN unseen_json TEXT NULL
    CHECK (unseen_json IS NULL OR json_valid(unseen_json));

CREATE INDEX idx_run_attempts_workspace ON run_attempts(workspace_id)
    WHERE workspace_id IS NOT NULL;

-- The setup script, by its digest, that last ended well in a folder a work has of its own.
CREATE TABLE environment_setup (
    folder TEXT PRIMARY KEY NOT NULL,
    digest TEXT NOT NULL
);
