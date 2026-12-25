-- What the commits between an attempt's start and its reported commit hold beside it, as JSON:
-- the commits no attempt had reported and the tests that existed before and changed. NULL for a
-- report accepted before Shadows read them.
ALTER TABLE run_attempts ADD COLUMN range_json TEXT NULL
    CHECK (range_json IS NULL OR json_valid(range_json));

-- What the executor said it did not verify, a JSON list; empty when it named nothing. NULL for a
-- report accepted before it was asked.
ALTER TABLE run_attempts ADD COLUMN not_verified_json TEXT NULL
    CHECK (not_verified_json IS NULL OR json_valid(not_verified_json));

-- Whether a finished check judged nothing: its command ended well and ran no test, or it could not
-- be run at all and nobody is asked to fix that. NULL for a result recorded before Shadows looked.
ALTER TABLE run_checks ADD COLUMN proved_nothing INTEGER NULL
    CHECK (proved_nothing IN (0,1));
ALTER TABLE run_recheck_results ADD COLUMN proved_nothing INTEGER NULL
    CHECK (proved_nothing IN (0,1));
ALTER TABLE run_closing_checks ADD COLUMN proved_nothing INTEGER NULL
    CHECK (proved_nothing IN (0,1));

-- Who made the mark, and what stood under it. NULL for a mark made before either was kept: every
-- one of those was recorded as the person's, whoever made it.
ALTER TABLE run_task_marks ADD COLUMN made_by TEXT NULL
    CHECK (made_by IN ('person','planner','external','shadows'));
ALTER TABLE run_task_marks ADD COLUMN stands_over TEXT NULL
    CHECK (stands_over IN ('passed','partly_proved','proved_nothing','not_passed','unchecked',
        'no_checks','no_commit','parts'));

-- A task's rechecks are read with its done mark.
CREATE INDEX idx_run_recheck_results_task ON run_recheck_results(workflow_id, version, task);
