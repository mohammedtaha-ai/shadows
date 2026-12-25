-- What a library item's own check answered when the person ran it on this computer. It names the
-- content it ran over, not the item's row: a changed item has no answer of its own, and the same
-- content added again keeps the one it had.
CREATE TABLE extension_trial (
    kind TEXT NOT NULL CHECK (kind IN ('plugin', 'skill')),
    name TEXT NOT NULL,
    digest TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('passed', 'failed', 'could_not_run')),
    -- Why there is no answer, for `could_not_run`.
    reason_json TEXT NULL CHECK (reason_json IS NULL OR json_valid(reason_json)),
    -- The end of what the check printed. NULL: it could not be cleared of the saved secrets.
    output TEXT NULL,
    system TEXT NOT NULL,
    started_at TEXT NOT NULL,
    took_ms INTEGER NOT NULL CHECK (took_ms >= 0),
    PRIMARY KEY (kind, name, digest),
    CHECK ((outcome = 'could_not_run') = (reason_json IS NOT NULL))
);
