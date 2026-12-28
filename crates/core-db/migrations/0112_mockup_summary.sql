-- What a mockup revision is, in a few lines. Revisions saved before have none.
ALTER TABLE mockup_revision ADD COLUMN summary TEXT CHECK (summary IS NULL OR json_valid(summary));
