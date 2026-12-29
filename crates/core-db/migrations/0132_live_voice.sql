-- The voice a live call speaks with. The provider's key is not here: it lives encrypted
-- under the scope `speech/{provider}`. Nothing said in a call is stored.
CREATE TABLE live_voice (
    singleton INTEGER PRIMARY KEY NOT NULL CHECK (singleton = 1),
    provider TEXT NOT NULL,
    voice TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
