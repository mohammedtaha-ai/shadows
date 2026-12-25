-- What the project's `.claude/settings.local.json` allowed before any session of Shadows' opened
-- in its folder: a JSON list with the SHA-256 of each rule. NULL until one has opened, and then
-- every rule in the file counts as found there.
ALTER TABLE project ADD COLUMN found_permissions TEXT;
