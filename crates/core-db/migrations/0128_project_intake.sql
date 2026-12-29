-- Taking in a project whose code Shadows did not build: who reads it, the areas it is
-- read by, the Planner's report and what the person chose. No row: it was never begun.
CREATE TABLE project_intake (
    project_id   TEXT PRIMARY KEY REFERENCES project(id) ON DELETE RESTRICT,
    state        TEXT NOT NULL CHECK (state IN ('reading', 'stopped', 'skipped')),
    -- Why it is stopped, for the person.
    why          TEXT NULL,
    -- The readers' harness, model and effort; none for one that was skipped.
    harness      TEXT NULL,
    model        TEXT NULL,
    effort       TEXT NULL,
    -- The Planner's conversation that hears it is read.
    thread_id    TEXT NULL REFERENCES planning_thread(id),
    -- How many times that conversation was told, so each time is said once.
    told         INTEGER NOT NULL DEFAULT 0,
    report_json  TEXT NULL CHECK (report_json IS NULL OR json_valid(report_json)),
    choice       TEXT NULL CHECK (choice IN ('keep', 'new_only', 'reorder')),
    started_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    CHECK (state = 'skipped' OR (harness IS NOT NULL AND model IS NOT NULL)),
    CHECK (choice IS NULL OR report_json IS NOT NULL)
);

CREATE TABLE intake_area (
    project_id   TEXT NOT NULL REFERENCES project_intake(project_id) ON DELETE CASCADE,
    number       INTEGER NOT NULL CHECK (number >= 1),
    -- Its title, paths and size, as the index divided the project.
    area_json    TEXT NOT NULL CHECK (json_valid(area_json)),
    state        TEXT NOT NULL CHECK (state IN ('waiting', 'reading', 'read', 'failed')),
    thread_id    TEXT NULL REFERENCES planning_thread(id),
    reason       TEXT NULL,
    report_json  TEXT NULL CHECK (report_json IS NULL OR json_valid(report_json)),
    finished_at  TEXT NULL,
    PRIMARY KEY (project_id, number),
    CHECK (state <> 'reading' OR thread_id IS NOT NULL),
    CHECK (state <> 'read' OR report_json IS NOT NULL)
);
CREATE INDEX intake_area_thread ON intake_area(thread_id);

-- A reader's grant: a thread's, with the tools that only look and one that reports.
ALTER TABLE mcp_grant ADD COLUMN reader INTEGER NOT NULL DEFAULT 0
    CHECK (reader IN (0, 1) AND (reader = 0 OR (kind = 'thread' AND designer = 0)));
