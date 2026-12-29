# Temporary files in local builds

Windows MSVC Cargo uses Node to launch test executables via the project runner.
Keep Node on PATH. The runner recognizes hashed test binaries in deps and
build/*/*/out. Ordinary applications and examples inherit their normal environment.
The standard npm test and build scripts for web and desktop use the same helper.
Run node --test scripts/elon-scratch.test.mjs from the repository root to check it.

Each managed invocation sets TMP, TEMP and TMPDIR for its own children to a fresh
directory under target/tmp. Success removes that directory only. Set ELON_KEEP_TEMP=1
to inspect a successful run. Failures print the retained path, and an interrupted
run may leave evidence there. Review retained directories individually once all
writers have stopped. The helper does not sweep previous directories or other projects.

Cargo incremental compilation defaults to off for this checkout, reducing duplicate
intermediate files at the cost of slower edits. Cargo build still caches compiled
dependencies and binaries. Files written directly by build scripts, custom temp paths,
app data, dist, release packages and worktrees are outside this cleanup. Do not delete
target wholesale: local vendor sources may live there.
