-- The function's own code when its task was marked done, as a hash: a text whose hash is that of
-- the code now still describes it. NULL for a record made before, or a symbol not found.
ALTER TABLE code_record_symbol ADD COLUMN fingerprint TEXT NULL;
