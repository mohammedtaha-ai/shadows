-- One ended turn of a project's session. The counters are what its program reported, NULL where it
-- reported none. `on_subscription` is 0 when nobody could tell what the account was.
CREATE TABLE project_usage (
    operation_id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    project_name TEXT NOT NULL,
    session TEXT NOT NULL,
    harness TEXT NOT NULL,
    model TEXT NOT NULL,
    on_subscription INTEGER NOT NULL CHECK (on_subscription IN (0, 1)),
    input_tokens INTEGER NULL CHECK (input_tokens >= 0),
    output_tokens INTEGER NULL CHECK (output_tokens >= 0),
    cached_read_tokens INTEGER NULL CHECK (cached_read_tokens >= 0),
    cached_write_tokens INTEGER NULL CHECK (cached_write_tokens >= 0),
    total_tokens INTEGER NULL CHECK (total_tokens >= 0),
    recorded_at TEXT NOT NULL
) STRICT;
CREATE INDEX project_usage_timestamp ON project_usage(julianday(recorded_at));

-- When this database began to count those turns: what ran before it is in no total.
CREATE TABLE project_usage_since (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    at TEXT NOT NULL
) STRICT;
INSERT INTO project_usage_since (id, at) VALUES (1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
