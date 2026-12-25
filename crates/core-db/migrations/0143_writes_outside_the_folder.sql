-- The files an attempt's own tool calls wrote outside the folder it worked in, a JSON list of whole
-- paths in the order they were written. NULL when no call named one, and for every attempt from
-- before Shadows looked.
ALTER TABLE run_attempts ADD COLUMN wrote_outside_json TEXT NULL
    CHECK (wrote_outside_json IS NULL OR json_valid(wrote_outside_json));
