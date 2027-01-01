-- What the harness says one turn spent, kept for every turn. Input leaves out what came from
-- the cache. NULL when the turn has not ended or the harness gave no number.
ALTER TABLE agent_invocation ADD COLUMN input_tokens INTEGER NULL CHECK (input_tokens >= 0);
ALTER TABLE agent_invocation ADD COLUMN output_tokens INTEGER NULL CHECK (output_tokens >= 0);
ALTER TABLE agent_invocation ADD COLUMN cache_read_tokens INTEGER NULL CHECK (cache_read_tokens >= 0);
ALTER TABLE agent_invocation ADD COLUMN cache_write_tokens INTEGER NULL CHECK (cache_write_tokens >= 0);
