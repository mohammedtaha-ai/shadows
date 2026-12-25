-- The folder a thread's session runs in when it is not the project's: the workspace of a work
-- or of a conversation. NULL is the project's own folder. A CLI resumes a session only from the
-- folder it began in, so it is set before the first session opens and never changes after.
ALTER TABLE planning_thread ADD COLUMN folder TEXT;
