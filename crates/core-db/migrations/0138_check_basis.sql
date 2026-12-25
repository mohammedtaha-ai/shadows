-- What a check's result stood on: its commit, that commit's files as one id, the files that stood
-- beside them, the files of its tests and who changed them last. Paths, Git's own ids and a digest
-- of the saved values; never a content or a value. NULL on a result from before.
ALTER TABLE run_checks ADD COLUMN basis_json TEXT NULL
    CHECK (basis_json IS NULL OR json_valid(basis_json));
ALTER TABLE run_recheck_results ADD COLUMN basis_json TEXT NULL
    CHECK (basis_json IS NULL OR json_valid(basis_json));
ALTER TABLE run_closing_checks ADD COLUMN basis_json TEXT NULL
    CHECK (basis_json IS NULL OR json_valid(basis_json));
