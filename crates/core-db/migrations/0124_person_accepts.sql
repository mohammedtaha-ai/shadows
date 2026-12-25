-- What the person accepted of the Claude Code settings a repository carries: a JSON list of
-- "<file> <sha256>", one for each file that starts something. NULL while nothing is accepted.
ALTER TABLE project ADD COLUMN accepted_settings TEXT;

-- The digest of a setup script an agent wrote and the person has not run yet. No task's Start
-- runs that script while it stands here.
ALTER TABLE project_environment ADD COLUMN setup_waits TEXT;
