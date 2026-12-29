# Temporary files in local builds

Windows MSVC Cargo uses Node to launch test executables via the project runner.
Keep Node on PATH. The runner recognizes hashed test binaries in deps and
build/*/*/out. Ordinary applications and examples inherit their normal environment.
The standard npm test and build scripts for web and desktop use the same helper.
Run node --test scripts/elon-scratch.test.mjs from the repository root to check it.

Each managed invocation sets TMP, TEMP and TMPDIR for its own children to a fresh
directory under target/tmp. Success removes that directory only. Set ELON_KEEP_TEMP=1
to retain the entire run even on failure. A failed child keeps its exit status
and a small JSON record in target/elon-runs. Command arguments, environment and
raw terminal output are not copied. Reports, images and unknown files stay in
the original scratch folder. Only recognized Node bytecode cache entries are
discarded. For selected Rust test SQLite files (4 KiB to 64 MiB), keep a gzip
copy instead of the original only if it saves at least 20% and round-trips
byte for byte. To review a database, copy the folder, decompress each .gz
there to its original name including any -wal and -shm before opening it.

If the launcher itself dies, recovery runs on the next managed invocation after
24 hours of inactivity, only if both recorded processes are gone and the folder
identity still matches. This is not a background service. Missing ownership
information, links, special files, .git, KEEP or .keep block automatic compaction.
Do not place your own files in a managed scratch folder. Retained failures are
not expired by age. Unregistered legacy folders are never swept.

Cargo incremental compilation defaults to off for this checkout, reducing duplicate
intermediate files at the cost of slower edits. Cargo build still caches compiled
dependencies and binaries. Files written directly by build scripts, custom temp paths,
app data, dist, release packages and worktrees are outside this cleanup. Do not delete
target wholesale: local vendor sources may live there.
