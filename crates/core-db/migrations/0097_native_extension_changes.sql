CREATE TABLE native_extension_change(
    command_id TEXT PRIMARY KEY NOT NULL,
    cli TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    action TEXT NOT NULL CHECK(action IN ('install','remove')),
    expected_revision TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN
      ('running','unknown','failed','succeeded','observed_present','observed_absent')),
    reason TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

CREATE UNIQUE INDEX native_change_pending ON native_extension_change(cli,profile_id,item_key)
WHERE state IN ('running','unknown');
