-- Limits belong to an account of a CLI, not to the CLI: a second account signed in to the same
-- CLI keeps its own row. account is the key of shadows-agent's AccountKey, '' when it is unknown.
DROP TABLE harness_limit;
CREATE TABLE harness_limit (
    harness_kind          TEXT NOT NULL,
    account               TEXT NOT NULL,
    five_hour_utilization REAL NULL,
    five_hour_resets_at   INTEGER NULL,
    seven_day_utilization REAL NULL,
    seven_day_resets_at   INTEGER NULL,
    observed_at           TEXT NOT NULL,
    PRIMARY KEY (harness_kind, account)
);

-- The account each CLI was last seen signed in to. Latest wins.
CREATE TABLE harness_account (
    harness_kind TEXT PRIMARY KEY,
    account      TEXT NOT NULL,
    seen_at      TEXT NOT NULL
);

-- The account the turn ran on; null when it was unknown.
ALTER TABLE agent_invocation ADD COLUMN account TEXT NULL;
