-- The pull request of a plan's branch, as the last read of it answered.
CREATE TABLE plan_pull_request (
    place_id     TEXT PRIMARY KEY REFERENCES plan_place(id) ON DELETE CASCADE,
    number       INTEGER NOT NULL,
    url          TEXT NOT NULL,
    -- The commit of the branch that was pushed last, and when.
    pushed_sha   TEXT NOT NULL,
    pushed_at    TEXT NOT NULL,
    -- What GitHub said last: state, checks, comments.
    read_json    TEXT NOT NULL CHECK (json_valid(read_json)),
    read_at      TEXT NOT NULL,
    -- Comments up to this time were sent to an executor.
    comments_until TEXT NULL
);
