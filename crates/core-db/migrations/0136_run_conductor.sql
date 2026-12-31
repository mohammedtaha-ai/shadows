-- The conversation that carries a plan version on: the last one to start, extend or judge one
-- of its tasks. Notices go there; without a row they go to the conversation that wrote it.
CREATE TABLE run_conductor (
    workflow_id TEXT PRIMARY KEY,
    thread_id   TEXT NOT NULL,
    at          TEXT NOT NULL
);
