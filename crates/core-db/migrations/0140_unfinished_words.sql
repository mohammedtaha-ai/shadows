-- What a running turn's agent has said that no entry holds yet, written over every few seconds. The
-- write that makes it an entry takes the row out, so a row that a start finds is what a program that
-- stopped suddenly left of an answer.
CREATE TABLE unfinished_words (
    operation_id TEXT PRIMARY KEY NOT NULL REFERENCES operation(id) ON DELETE CASCADE,
    thread_id TEXT NOT NULL REFERENCES planning_thread(id) ON DELETE CASCADE,
    -- The name its agent's entries carry.
    author_id TEXT NOT NULL,
    body TEXT NOT NULL,
    kept_at TEXT NOT NULL
);
