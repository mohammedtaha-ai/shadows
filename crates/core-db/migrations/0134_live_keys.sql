-- The person's keys for live calls, tried in the order of `position`. A key's value is not
-- here: it lives encrypted under `secret_scope`. `revision` grows when the value is replaced,
-- so what a call learned about the old value is not written on the new one.
CREATE TABLE live_key (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    secret_scope TEXT NOT NULL UNIQUE,
    position INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('untried', 'works', 'limited', 'refused')),
    -- When the provider said the limit ends; NULL when it did not say.
    limited_until TEXT,
    state_at TEXT NOT NULL,
    revision INTEGER NOT NULL
);

-- The one key saved before there were several stays where it is and becomes the first.
INSERT INTO live_key (id, name, secret_scope, position, state, limited_until, state_at, revision)
SELECT 'first', 'Gemini', profile, 0, 'untried', NULL, updated_at, 0
FROM secret_env WHERE profile = 'speech/gemini' AND name = 'SPEECH_API_KEY';
