-- The usage limit that cut a turn, or the attempt whose turn it was, as JSON; null for any other
-- ending. The status stays Failed (failed).
ALTER TABLE operation ADD COLUMN limit_json TEXT NULL
    CHECK (limit_json IS NULL OR json_valid(limit_json));
ALTER TABLE run_attempts ADD COLUMN limit_json TEXT NULL
    CHECK (limit_json IS NULL OR json_valid(limit_json));

-- Whom a turn acts for, 'person' or 'shadows', written with its Pending operation. Null for a
-- turn from before, which counts as Shadows'.
ALTER TABLE agent_invocation ADD COLUMN begun_by TEXT NULL
    CHECK (begun_by IS NULL OR begun_by IN ('person','shadows'));

-- The accounts a usage limit cut, each until a turn the person began after cut_at completes on
-- it. account is '' when it is unknown.
CREATE TABLE account_wait (
    harness_kind TEXT NOT NULL,
    account      TEXT NOT NULL,
    operation_id TEXT NOT NULL,
    limit_json   TEXT NOT NULL CHECK (json_valid(limit_json)),
    cut_at       TEXT NOT NULL,
    PRIMARY KEY (harness_kind, account)
);
