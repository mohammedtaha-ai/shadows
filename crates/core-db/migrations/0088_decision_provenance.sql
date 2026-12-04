-- A decision names the Planner's conversation or the external grant that proposed it, and every
-- external proposal keeps its connection on its own row: unlinking a project deletes the link
-- the connection was read through.
ALTER TABLE design_decisions RENAME TO design_decisions_legacy;
CREATE TABLE design_decisions (
    project_id TEXT NOT NULL,
    decision_id TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version >= 1),
    title TEXT NOT NULL,
    decision TEXT NOT NULL,
    rationale TEXT NOT NULL,
    source TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('proposed','accepted','superseded')),
    proposed_by TEXT NOT NULL,
    approved_by_json TEXT CHECK (approved_by_json IS NULL OR json_valid(approved_by_json)),
    created_at TEXT NOT NULL,
    accepted_at TEXT,
    thread_id TEXT NULL REFERENCES planning_thread(id) ON DELETE RESTRICT,
    grant_id TEXT NULL REFERENCES mcp_grant(id),
    connection_id TEXT NULL,
    PRIMARY KEY (project_id, decision_id, version),
    CHECK ((thread_id IS NULL) <> (grant_id IS NULL))
);
INSERT INTO design_decisions (
    project_id, decision_id, version, title, decision, rationale, source, state, proposed_by,
    approved_by_json, created_at, accepted_at, thread_id, grant_id, connection_id
)
SELECT
    d.project_id, d.decision_id, d.version, d.title, d.decision, d.rationale, d.source, d.state,
    d.proposed_by, d.approved_by_json, d.created_at, d.accepted_at,
    (SELECT t.id FROM planning_thread t WHERE t.id = d.proposed_by),
    CASE WHEN EXISTS (SELECT 1 FROM planning_thread t WHERE t.id = d.proposed_by) THEN NULL
         ELSE (SELECT g.id FROM mcp_grant g WHERE g.id = d.proposed_by) END,
    (SELECT c.connection_id FROM external_connection_project c WHERE c.grant_id = d.proposed_by)
FROM design_decisions_legacy d;
DROP TABLE design_decisions_legacy;

ALTER TABLE design_vision_proposal ADD COLUMN connection_id TEXT NULL;
ALTER TABLE design_map_proposal ADD COLUMN connection_id TEXT NULL;
ALTER TABLE design_roadmap_proposal ADD COLUMN connection_id TEXT NULL;
UPDATE design_vision_proposal SET connection_id =
    (SELECT c.connection_id FROM external_connection_project c WHERE c.grant_id = design_vision_proposal.grant_id)
 WHERE grant_id IS NOT NULL;
UPDATE design_map_proposal SET connection_id =
    (SELECT c.connection_id FROM external_connection_project c WHERE c.grant_id = design_map_proposal.grant_id)
 WHERE grant_id IS NOT NULL;
UPDATE design_roadmap_proposal SET connection_id =
    (SELECT c.connection_id FROM external_connection_project c WHERE c.grant_id = design_roadmap_proposal.grant_id)
 WHERE grant_id IS NOT NULL;
