-- What the project's Planner and designer open with. `full`: everything their CLI comes with
-- (its tools, skills, plugins, the person's settings and MCP servers). `focused`: only the
-- tools Shadows names. A person who wants the restriction chooses it.
ALTER TABLE project ADD COLUMN agent_tools TEXT NOT NULL DEFAULT 'full'
    CHECK (agent_tools IN ('full', 'focused'));
