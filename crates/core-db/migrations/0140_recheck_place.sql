-- A branch recheck must resume in the same worktree, including a task's own branch.
ALTER TABLE run_rechecks ADD COLUMN place_id TEXT REFERENCES plan_place(id);
