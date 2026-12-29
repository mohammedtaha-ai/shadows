-- The saved provider a CLI session ran on. A session without a row ran on the account the CLI is
-- signed in to. Its transcript is in that provider's own home, so only that provider resumes it.
CREATE TABLE provider_session (
    session_id TEXT PRIMARY KEY NOT NULL,
    provider_slug TEXT NOT NULL,
    created_at TEXT NOT NULL
);
