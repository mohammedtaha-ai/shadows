-- The person took the work over then, and no agent has gone on in it since.
ALTER TABLE workspace ADD COLUMN taken_over_at TEXT NULL;

-- The person made the result ready themselves: their line on what they did, and when. NULL for a
-- result an agent reported.
ALTER TABLE workspace ADD COLUMN made_ready_json TEXT NULL
    CHECK (made_ready_json IS NULL OR json_valid(made_ready_json));
