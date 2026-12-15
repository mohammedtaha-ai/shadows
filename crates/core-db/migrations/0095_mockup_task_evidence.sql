ALTER TABLE mockup_revision ADD COLUMN task_evidence TEXT CHECK (task_evidence IS NULL OR json_valid(task_evidence));
