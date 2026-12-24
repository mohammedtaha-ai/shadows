-- An executor is chosen for a task or for a part of one, whose rows are in two tables: the
-- choice goes with whichever row it names, by trigger where a foreign key named one table.
CREATE TABLE run_task_executors_new (
    task_id TEXT PRIMARY KEY NOT NULL,
    plan_id TEXT NOT NULL,
    harness TEXT NOT NULL,
    model TEXT NOT NULL,
    effort TEXT,
    chosen_by TEXT NOT NULL CHECK (chosen_by IN ('person', 'planner', 'external')),
    chosen_at TEXT NOT NULL
);

INSERT INTO run_task_executors_new
    (task_id, plan_id, harness, model, effort, chosen_by, chosen_at)
SELECT task_id, plan_id, harness, model, effort, chosen_by, chosen_at
FROM run_task_executors;

DROP TABLE run_task_executors;

ALTER TABLE run_task_executors_new RENAME TO run_task_executors;

CREATE TRIGGER run_task_executors_task_gone AFTER DELETE ON task
BEGIN DELETE FROM run_task_executors WHERE task_id = OLD.id; END;

CREATE TRIGGER run_task_executors_part_gone AFTER DELETE ON task_split_part
BEGIN DELETE FROM run_task_executors WHERE task_id = OLD.id; END;

-- The checks a divided task kept, run by Shadows on the project once its parts are done.
CREATE TABLE run_closing_checks (
    workflow_id TEXT NOT NULL,
    version     INTEGER NOT NULL,
    task        INTEGER NOT NULL,
    check_id    TEXT NOT NULL,
    ordinal     INTEGER NOT NULL,
    outcome     TEXT NULL CHECK (outcome IS NULL OR outcome IN
        ('passed','failed','timed_out','inconclusive','not_run')),
    exit_code   INTEGER NULL,
    head        TEXT NULL,
    output      TEXT NULL,
    started_at  TEXT NOT NULL,
    finished_at TEXT NULL,
    PRIMARY KEY (workflow_id, version, task, check_id),
    CHECK ((outcome IS NULL) = (finished_at IS NULL))
);
