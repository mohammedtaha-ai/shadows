-- How much care a person asks for one task, and what Shadows read from the task's paths when
-- they chose. It holds for the copies of the task in later versions too, until one has its own.
-- The row names a task or a part of one, whose rows are in two tables.
CREATE TABLE task_tier_choice (
    task_id TEXT PRIMARY KEY NOT NULL,
    plan_id TEXT NOT NULL,
    -- NULL: the person gave the task back to what Shadows reads.
    tier TEXT NULL CHECK (tier IS NULL OR tier IN ('words','ordinary','shared','guarded')),
    seen TEXT NOT NULL CHECK (seen IN ('words','ordinary','shared','guarded')),
    chosen_at TEXT NOT NULL
);

CREATE INDEX task_tier_choice_of_plan ON task_tier_choice (plan_id);

CREATE TRIGGER task_tier_choice_task_gone AFTER DELETE ON task
BEGIN DELETE FROM task_tier_choice WHERE task_id = OLD.id; END;

CREATE TRIGGER task_tier_choice_part_gone AFTER DELETE ON task_split_part
BEGIN DELETE FROM task_tier_choice WHERE task_id = OLD.id; END;
