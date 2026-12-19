-- A session the harness no longer holds is renewed at opening, and that
-- renewal forgets what the thread's session heard, as a compaction does.
CREATE TABLE context_forget_next (
    seq INTEGER PRIMARY KEY,
    thread_id TEXT NOT NULL REFERENCES planning_thread(id),
    operation_id TEXT REFERENCES operation(id),
    reason TEXT NOT NULL CHECK(reason IN ('compaction','request','session_expired')),
    trigger TEXT,
    created_at TEXT NOT NULL
);
INSERT INTO context_forget_next(seq,thread_id,operation_id,reason,trigger,created_at)
    SELECT seq,thread_id,operation_id,reason,trigger,created_at FROM context_forget;
DROP TABLE context_forget;
ALTER TABLE context_forget_next RENAME TO context_forget;
CREATE INDEX context_forget_thread ON context_forget(thread_id,seq);
