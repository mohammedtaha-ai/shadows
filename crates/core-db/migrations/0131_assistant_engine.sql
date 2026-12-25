-- Which engine an AYLUL agent runs on: Claude Code in the agent's own home, or Shadows' own.
ALTER TABLE aylul_agent ADD COLUMN engine TEXT NOT NULL DEFAULT 'claude_code'
    CHECK (engine IN ('claude_code', 'shadows'));

-- The person's assistant: its grant reads every project and writes none.
ALTER TABLE mcp_grant ADD COLUMN assistant INTEGER NOT NULL DEFAULT 0
    CHECK (assistant IN (0, 1));
