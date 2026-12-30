-- A matching HEAD alone cannot distinguish a check run on local edits.
-- Older results remain visible but have no recorded clean-tree evidence.
ALTER TABLE run_checks ADD COLUMN clean_tree INTEGER NOT NULL DEFAULT 0;
ALTER TABLE run_recheck_results ADD COLUMN clean_tree INTEGER NOT NULL DEFAULT 0;
