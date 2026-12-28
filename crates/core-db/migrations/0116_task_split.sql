-- A task of an approved version divided into parts after its approval. The approved rows
-- stay as they are; a part refers to pieces of its task by their ids in the contract.
CREATE TABLE task_split_part (
    id          TEXT PRIMARY KEY,
    workflow_id TEXT NOT NULL,
    parent      INTEGER NOT NULL,
    ordinal     INTEGER NOT NULL CHECK (ordinal BETWEEN 1 AND 999),
    -- What attempts, done marks and links name the part by.
    number      INTEGER NOT NULL,
    part_json   TEXT NOT NULL CHECK (json_valid(part_json)),
    -- The same part of the version before.
    copied_from TEXT NULL REFERENCES task_split_part(id) ON DELETE SET NULL,
    created_at  TEXT NOT NULL,
    UNIQUE (workflow_id, parent, ordinal),
    UNIQUE (workflow_id, number),
    FOREIGN KEY (workflow_id, parent) REFERENCES task(workflow_id, number) ON DELETE RESTRICT
);
