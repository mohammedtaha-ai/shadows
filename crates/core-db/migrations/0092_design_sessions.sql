CREATE TABLE design_session_offer (
    id TEXT PRIMARY KEY NOT NULL,
    parent_thread_id TEXT NOT NULL REFERENCES planning_thread(id),
    screens_json TEXT NOT NULL CHECK (json_valid(screens_json))
) STRICT;

ALTER TABLE planning_thread ADD COLUMN design_offer_id TEXT REFERENCES design_session_offer(id);
ALTER TABLE planning_thread ADD COLUMN design_parent_thread_id TEXT REFERENCES planning_thread(id);
CREATE UNIQUE INDEX planning_thread_design_offer ON planning_thread(design_offer_id)
    WHERE design_offer_id IS NOT NULL;

ALTER TABLE mcp_grant ADD COLUMN designer INTEGER NOT NULL DEFAULT 0
    CHECK (designer IN (0, 1) AND (designer = 0 OR kind = 'thread'));
