-- What every file imports, by the names it writes, derived from the files as
-- `code_symbol` is: it can be deleted and rebuilt. Which file a name stands for is
-- found when it is asked, since other files decide it.
CREATE TABLE code_import (
    project_id TEXT NOT NULL,
    path_key   TEXT NOT NULL,
    ordinal    INTEGER NOT NULL CHECK (ordinal >= 0),
    line       INTEGER NOT NULL CHECK (line >= 1),
    name       TEXT NOT NULL,
    PRIMARY KEY (project_id, path_key, ordinal),
    FOREIGN KEY (project_id, path_key) REFERENCES code_file(project_id, path_key) ON DELETE CASCADE
) WITHOUT ROWID;

-- The package or namespace a file declares, as Java, Kotlin, C# and PHP do.
ALTER TABLE code_file ADD COLUMN package TEXT NULL;
