-- What every file of a project defines, derived from the files: it can be
-- deleted and rebuilt, and carries no command or journal row.

-- The reader that last read the file (`shadows_index::VERSION`). 0 is a file
-- stored before its symbols were kept: the next scan reads it once.
ALTER TABLE code_file ADD COLUMN outline_version INTEGER NOT NULL DEFAULT 0;

-- Ordinal 0 is the file itself (kind `file`), found by its path and first doc
-- line; its definitions follow in file order.
CREATE TABLE code_symbol (
    id         INTEGER PRIMARY KEY,
    project_id TEXT NOT NULL,
    path_key   TEXT NOT NULL,
    ordinal    INTEGER NOT NULL CHECK (ordinal >= 0),
    path       TEXT NOT NULL,
    name       TEXT NOT NULL,
    kind       TEXT NOT NULL,
    parent     TEXT NULL,
    line       INTEGER NOT NULL CHECK (line >= 1),
    end_line   INTEGER NOT NULL,
    signature  TEXT NOT NULL,
    doc        TEXT NULL,
    public     INTEGER NOT NULL CHECK (public IN (0, 1)),
    test       INTEGER NOT NULL CHECK (test IN (0, 1)),
    UNIQUE (project_id, path_key, ordinal),
    FOREIGN KEY (project_id, path_key) REFERENCES code_file(project_id, path_key) ON DELETE CASCADE
);
CREATE INDEX code_symbol_name ON code_symbol(project_id, name COLLATE NOCASE);

-- The words of each row's name (split, and joined back in pairs), of what it is
-- inside, of its path, its signature and its doc. Contentless: `code_symbol`
-- holds the text, by the same rowid.
CREATE VIRTUAL TABLE code_symbol_search USING fts5(
    name, parent, path, signature, doc,
    content = '', contentless_delete = 1,
    tokenize = 'porter unicode61 remove_diacritics 2'
);

-- A file's deletion cascades to its symbols, and this takes their words.
CREATE TRIGGER code_symbol_search_gone AFTER DELETE ON code_symbol BEGIN
    DELETE FROM code_symbol_search WHERE rowid = old.id;
END;
