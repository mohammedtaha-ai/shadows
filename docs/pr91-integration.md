# PR 91 integration notes

## Scope and review order

The public RC14 head was 4b988e3b. The local cleanup commits end at edec3087. Both histories are retained. The other parent is upstream live-call at 3ba49445, including main at 101ba620. At integration time the live branch had 21 commits outside main. Review the product delta with `git diff 3ba49445 HEAD` on this branch. Merging this PR into main before live-call lands would also ship live-call. Please land or coordinate that dependency first.

The trial merge produced 427 conflicted paths. The implementation uses the upstream tree as its baseline and ports selected behavior. The old RC14 application and its database are a separate product snapshot. This branch is not a drop-in update for an installed RC14 desktop.

## Decisions

| Area | Decision and reason |
| --- | --- |
| Product shell and visibility | Keep Shadows Home, project stage, waiting items, conversations, plan branches, side panels, Galaxy and the upstream English, Arabic and Spanish catalogs. A second dashboard, duplicate locale engine or rebranded shell would split navigation and maintenance. |
| Providers, speech and recovery | Retain upstream provider sessions, role models, project intake, assistant engine and live-call transcripts. Keep the existing run recovery for interrupted operations, queued notices, unfinished checks and GitHub polling. Do not copy credentials, add a machine-specific provider alias or overwrite project folders with an older session model. |
| Agent memory | RC14 adds readable notes and lesson history. Shadows already has permanent agent homes, instructions and conversation context. Keep those access boundaries. A future notes viewer needs project-scoped reads, provenance, explicit forgetting and a migration for lessons. No automatic import of private agent files. |
| Execution | Keep plan and task branches, the separate-folder choice, dirty checkout isolation and GitHub reviews. Force untracked and dirty submodule visibility even when local Git status hides them. Keep worktrees containing ignored files or a different branch. A missing folder does not trigger a global prune on completion. Keep the branch if preserving its merged ref fails. This is Git isolation, not a process sandbox. |
| Verification | Pass command results through one classifier in the shared check executor. Known empty or skipped-only summaries become inconclusive even at exit zero. Unknown or truncated output is not guessed at. This does not prove assertions test the right thing. |
| Automatic landing | Preserve opt-in and explicit manual review. Check the actual branch delta before automatic landing. Empty or unmeasurable diffs, deletion, binary, selected auth, deployment, dependency, payment and migration paths, over 30 files or over 1,000 changed lines require review. Heuristics are conservative and do not infer business risk from every filename. Require a passing command on the same head or passing GitHub checks. Missing CI alone is not evidence. Automatic paths no longer write the manual merging state while waiting. |
| Inspection | Explicit English and Arabic review requests on eligible planner turns use the existing inventory and text reader on a blocking worker. Compare inventory stamps before and after. Count unsupported, excluded and unreadable entries separately. Scan eligible sources without a 40-file sample. Keep at most 250,000 duplicate fingerprints and 4,096 leads, and send a short representative summary with test recipes, not source bodies. Large projects pay a second enumeration. Static hints need reproduction. |
| File editing | From Files, open a complete single-page source and choose Edit a copy. Copy the draft or confirm discarding it. A changed digest on refresh warns without replacing the draft. No server writes. RC14 direct saves require the person-only grant, idempotent write journal and attribution to distinguish user edits from agent changes. Bringing in only the write endpoint would undermine that separation. Drafts are temporary, not recoverable across navigation. |
| Build hygiene | See [local scratch](elon-ux/local-scratch.md). Node is needed on PATH for Windows x64 MSVC Cargo launches. Incremental compilation defaults off to limit cache growth. Set CARGO_INCREMENTAL=1 for faster local iteration. Ordinary npm build/test entry points isolate temporary output, leave deliverables alone and retain failure evidence. No scheduled deletion or system-wide sweep. |

## Storage boundary

Upstream 124 is code import while RC14 124 is person acceptance. Later records also collide. Keep upstream SQL and checksums intact. A recorded RC14 123 workspaces migration gives an actionable refusal before applying upstream SQL. Keep RC14 on its own database and use a separate path here. Never remove migration records to force an upgrade. No bidirectional data conversion is claimed.

## Verification on Windows

- 1,359 web tests in 210 files, web build and lint, desktop frontend and companion build, 11 desktop tests and five scratch tests passed. Mockup tests emitted local fixture 404 and disabled module-loading diagnostics. Vite reported chunking warnings.
- 59 library tests across codebase, core-db, core-turns and core-runs. Six Git branch integration tests plus a seventh automatic-merge test passed against disposable repositories. This includes hidden untracked files, ignored evidence, sensitive edits and missing checks, with explicit manual landing still available.
- Ran the Shadows daemon with an isolated SQLite database. In Edge, opened the project, edited a copy, discarded it, verified the original text, and reloaded a conversation. Both Claude Code (Max) and Codex (ChatGPT) via Shadows identified an intentional 5 vs 6 arithmetic error by reading the fixture. A later Codex turn reported 52/52 eligible files and the last-file stub from the supplied review without requesting tools.
- Tested the main schema shape by cloning the populated disposable DB, omitting only live_voice and its migration 132 while retaining 133, then opening the copy through the integrated daemon. It applied 132, returned both prior replies, passed integrity_check and had no foreign key errors. A separate library test checks refusal of the RC14 marker.
- Scope limits: no production database, real GitHub auto-merge, microphone call, installed desktop package, exhaustive test matrix or cross-platform certification. These are targeted checks during integration. The live provider examples are connectivity and context checks, not a model benchmark.
