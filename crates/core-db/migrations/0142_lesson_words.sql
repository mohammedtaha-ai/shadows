-- What the person said of the lesson a stopped task left: words of their own for it, or that it is
-- gone. It is said of the task in every version of its plan, so each copy the task had then has a
-- row, and a later stop of any copy meets it.
CREATE TABLE run_lesson_words (
    task_id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    -- NULL: the person removed the lesson, and no record of the task is kept again.
    words TEXT NULL,
    said_at TEXT NOT NULL
);

CREATE INDEX run_lesson_words_of_project ON run_lesson_words (project_id);

CREATE INDEX idx_run_lessons_project ON run_lessons (project_id, created_at);
