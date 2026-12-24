-- Speech: who turns the person's voice into text and who reads a reply aloud. A provider's
-- key is not here: it lives encrypted under the scope `speech/{id}`. No audio is stored.
CREATE TABLE speech_provider (
    id TEXT PRIMARY KEY NOT NULL CHECK (id IN ('openai', 'groq', 'elevenlabs', 'minimax', 'local')),
    base_url TEXT NOT NULL,
    stt_model TEXT NOT NULL,
    tts_model TEXT NOT NULL,
    voice TEXT NOT NULL,
    language TEXT NOT NULL CHECK (language IN ('auto', 'ar', 'en')),
    speed REAL NOT NULL CHECK (speed BETWEEN 0.5 AND 2.0),
    updated_at TEXT NOT NULL
);

-- What the person picked; NULL leaves the choice to the first provider that is ready.
-- `browser` is the system's own voice.
CREATE TABLE speech_choice (
    singleton INTEGER PRIMARY KEY NOT NULL CHECK (singleton = 1),
    listen TEXT CHECK (listen IN ('openai', 'groq', 'elevenlabs', 'minimax', 'local')),
    speak TEXT CHECK (speak IN ('openai', 'groq', 'elevenlabs', 'minimax', 'local', 'browser'))
);
