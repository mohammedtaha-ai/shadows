-- Reads that went through whole tables: a project's events of one kind (each page of a project
-- asks for them), and what belongs to one conversation, attempt or project.
CREATE INDEX idx_event_project_kind ON durable_event(project_id, kind)
    WHERE project_id IS NOT NULL;
CREATE INDEX idx_event_connection_issued ON durable_event(seq)
    WHERE kind = 'ExternalConnectionIssued';
CREATE INDEX idx_run_attempts_thread ON run_attempts(thread_id);
CREATE INDEX idx_run_attempts_state ON run_attempts(state);
CREATE INDEX idx_mcp_grant_thread ON mcp_grant(thread_id);
CREATE INDEX idx_run_agent_messages_attempt ON run_agent_messages(attempt_id);
CREATE INDEX idx_run_rechecks_project ON run_rechecks(project_id);
CREATE INDEX idx_invocation_context_thread ON invocation_context(thread_id);
