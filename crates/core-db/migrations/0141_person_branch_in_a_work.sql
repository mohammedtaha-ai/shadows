-- The person's branch is being brought into the work's own, with the folders this makes: written
-- before the work's folder changes, and gone again once that is finished or taken back.
ALTER TABLE workspace ADD COLUMN bringing_in_json TEXT NULL
    CHECK (bringing_in_json IS NULL OR json_valid(bringing_in_json));

-- The last time that happened, with the files that came to hold both versions.
ALTER TABLE workspace ADD COLUMN brought_in_json TEXT NULL
    CHECK (brought_in_json IS NULL OR json_valid(brought_in_json));

-- What a deleted work was before: a result can be in the person's branch without a commit of
-- Shadows' own, when they merged it themselves.
ALTER TABLE workspace ADD COLUMN ended_as TEXT NULL;
UPDATE workspace SET ended_as = 'applied' WHERE state = 'deleted' AND applied_commit IS NOT NULL;
