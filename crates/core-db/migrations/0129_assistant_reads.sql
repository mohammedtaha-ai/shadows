CREATE TABLE aylul_agent_project (
    agent_slug TEXT NOT NULL REFERENCES aylul_agent(slug),
    project_id TEXT NOT NULL REFERENCES project(id),
    PRIMARY KEY (agent_slug, project_id)
) STRICT;

ALTER TABLE aylul_agent ADD COLUMN projects_revision INTEGER NOT NULL DEFAULT 0;

ALTER TABLE mcp_grant ADD COLUMN assistant INTEGER NOT NULL DEFAULT 0
    CHECK (assistant IN (0, 1) AND (assistant = 0 OR kind = 'thread'));
