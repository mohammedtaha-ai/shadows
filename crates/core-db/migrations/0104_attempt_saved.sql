-- The uncommitted files an attempt left when it ended without a commit: what was copied, what
-- the cleaning did with each file, and which later attempt got them back or went on without them.
-- commit_sha stays null when no copy could be taken; then every file is still in the folder.
CREATE TABLE run_attempt_saved (
    attempt_id TEXT PRIMARY KEY REFERENCES run_attempts(id) ON DELETE CASCADE,
    commit_sha TEXT NULL,
    files_json TEXT NOT NULL CHECK (json_valid(files_json)),
    saved_at TEXT NOT NULL,
    cleaned_at TEXT NULL,
    restoring_by TEXT NULL,
    restored_at TEXT NULL,
    restored_by TEXT NULL,
    skipped_by TEXT NULL
);
