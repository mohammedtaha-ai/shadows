-- What a check that passed says without the work it judges. NULL for one that was never asked: it
-- did not pass, or it ran before Shadows tried.
ALTER TABLE run_checks ADD COLUMN witness_json TEXT NULL
    CHECK (witness_json IS NULL OR json_valid(witness_json));

-- The files a run has out of a work's folder: written before the first one goes and removed once
-- the last one is back, so that a start after a crash brings them back.
CREATE TABLE workspace_without (
    workspace_id TEXT PRIMARY KEY NOT NULL REFERENCES workspace(id),
    taken_json   TEXT NOT NULL CHECK (json_valid(taken_json)),
    taken_at     TEXT NOT NULL
);
