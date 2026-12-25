-- The digest of the repository's settings the person said no to: nothing asks about that very
-- content again. NULL while they refused none.
ALTER TABLE project ADD COLUMN refused_settings TEXT;

-- Who wrote the setup script that waits for the person, and when: the conversation whose agent
-- saved it, or NULL for an agent connected from outside. Both mean nothing while none waits.
ALTER TABLE project_environment ADD COLUMN setup_waits_by TEXT;
ALTER TABLE project_environment ADD COLUMN setup_waits_since TEXT;
