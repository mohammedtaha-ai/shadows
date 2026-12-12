CREATE TABLE design_target_resolution(
    entry_id TEXT PRIMARY KEY NOT NULL REFERENCES thread_entry(id),
    status TEXT NOT NULL CHECK(status IN ('confirmed','dismissed'))
) STRICT;
