-- How the files a move writes over or removes ended their lines, where Git would write them with
-- others: a JSON list of path, blob and ends, never a word of a file. It is put back once the move
-- is over, also after a stop. NULL when Git would change none.
ALTER TABLE workspace_move ADD COLUMN line_ends_json TEXT NULL
    CHECK (line_ends_json IS NULL OR json_valid(line_ends_json));
