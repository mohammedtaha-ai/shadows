CREATE TABLE codex_designer_instructions_version (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES project(id),
    number INTEGER NOT NULL CHECK (number >= 1),
    body TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE (project_id, number)
) STRICT;

CREATE TABLE codex_designer_extension (
    project_id TEXT NOT NULL REFERENCES project(id),
    extension_id TEXT NOT NULL REFERENCES aylul_extension(id) ON DELETE CASCADE,
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    PRIMARY KEY (project_id, extension_id)
) STRICT;

CREATE TABLE codex_designer_mcp (
    project_id TEXT NOT NULL REFERENCES project(id),
    mcp_id TEXT NOT NULL REFERENCES aylul_mcp_server(id) ON DELETE CASCADE,
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    PRIMARY KEY (project_id, mcp_id)
) STRICT;
