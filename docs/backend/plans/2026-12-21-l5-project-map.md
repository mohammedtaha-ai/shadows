# L5 · One map of the project, from its goals to its files: Plan

Status: **draft**, waiting for Mohammed's answers to the open questions at the end, then for a review
by the backend and frontend leads, then for his approval. Its tasks are not in any stages file.

**Where it comes from:** Mohammed, 2026-12-21: "a drawing like the plans' drawing that joins the
project's state from every side: the vision, the plans, the tasks, the tasks' own files and the
executor". He was looking at Rasid's State page: 26 of 26 tasks done, shown as text, with the same
four plans repeated under each part.

**Goal:** from one page, the person can answer:
- What has the project reached, and which goal or outcome does each plan serve?
- Who is working now, on which files, and what is stuck?
- For one file: which part owns it, which tasks made or changed it, and who is on it now?

## What exists today

| Surface | Holds | Lacks |
|---|---|---|
| State (`/projects/$projectId/state`, `ProjectState::state_for`) | Stage, parts with their plans, task counts, outcomes with counts, gaps | A drawing; tasks and files; an outcome's plans, unless asked one at a time |
| Plan map (`/projects/$projectId/map`, `Plans::map`) | Each plan and the task links between plans, drawn with React Flow | Progress, outcomes, parts, executors |
| Plan page graph (`workflows/plan-graph.tsx`) | A plan's tasks and their links | Files |
| Task page | Attempts, diff, checks; after L4, each attempt's files | Anything above the task |

The facts are recorded. What is missing is one read that joins the top levels, and one page that goes
from a level to the next.

### The links that are really recorded

```text
vision item ◄── serves ── part ◄── planned in ── plan ── serves ──► outcome
                                                  │
                                                  ├── tasks ── needs ──► tasks (of any plan)
                                                  │     ├── contract files, writes
                                                  │     └── attempts ── executor, commit, checks, files (B-325)
                                                  └── task links ──► other plans
```

- A vision item reaches a plan **through a part** (`PartContent.serves`). An outcome holds no link to
  a vision item. The map draws that path and never invents a direct line.
- A decision is pinned to tasks, not to files.

## Decisions proposed

1. **2D, not 3D.** The page is read, and labels in a 3D scene hide each other. React Flow, the layout
   (`placeGraph`), the edges and the theme are already here. No new dependency.
2. **Levels, not everything at once.** Rasid has 26 tasks today, and a project can have hundreds.
   Each level is a drawing small enough to read; a click opens the next, and a breadcrumb goes back.
3. **The map shows what Shadows knows; it does not decide.** Whether a task may start, which check
   is inconclusive and who holds a scope stay with `Runs` and `Plans`. The map reads their answers.
4. **It adds no third map.** The project map becomes the first view of the State page, beside the
   list that is there now. The Plan map's page is merged into it (question 2).
5. **State in words and shape, not by colour alone.**

## The levels

| Level | Drawn | Opens |
|---|---|---|
| 1 · Project | Outcomes, the plans that serve them, the links between plans. Each plan: tasks done of total, how many executors run, what is stuck. A part or a vision item chosen in the side list highlights its plans. | A plan |
| 2 · Plan | The plan page's own graph, each task with its state, its executor and its count of changed files | A task |
| 3 · Task | The task, the tasks it needs and those that wait for it, its files from B-325, its last checks, its commit | A file, or the task page |
| 4 · File | The part that owns its folder, the tasks that declare it, the attempts whose commits changed it, the attempt that may write it now | A task |

**Stuck** at level 1 is one of these, each read from its owner: the task's latest attempt failed,
stopped or was interrupted; its checks failed or were inconclusive; it waits for the limit to reset
(L1); a plan waits for the person's approval.

## Global constraints

- Start at `crates/shadows-core/src/app.rs`. The join belongs to `ProjectState`
  (`crates/project-state`), which composes its owners' public reads and holds no table. What a file
  is to a task belongs to `Runs`. No new service.
- One read per level, bounded, each with a `more` count. No request per node.
- Live through the stream the State page already follows (`TaskProgressChanged`, the plan events,
  the design events): the page reads again, it does not patch the drawing.
- Served type changes regenerate `api/openapi.json` in the backend task and `web/src/api/schema.d.ts`
  in the web task. Each task updates its contract and the code map.
- The owner spec is `docs/backend/specs/2026-11-19-project-code-record-design.md` §5, amended.
- Each behaviour task ends with a live check on Rasid or Nabd.

## Order

L4 first: level 3 reads B-325. Then slice 1, used by Mohammed on Rasid before slice 2 starts.

- **Slice 1, one path end to end:** B-327 → F-202 → F-203. Project → plan → task → its files.
- **Slice 2, the file's side:** B-328 → F-204.

---

## Slice 1

### B-327 · `ProjectState::map`: the project's top level in one read

**Change:** `map(project) -> ProjectMap`, served at `GET /api/projects/{id}/project-map`, composed
from `facts` (which `state_for` already reads), `Plans::map`, the outcomes each plan serves, and
Runs' latest attempt states:
- `outcomes`: id, title, order, task counts.
- `plans`: each Active plan once. Its id, title, live version, Draft, the ids of the outcomes and
  parts it is tied to, its task counts, `running`, and `stuck` (each with a task number and a reason).
- `links`: between plans, with the number of task links and whether one is broken.
- `parts`: id, parent, title and the vision items it serves; `vision`: those items' ids and texts.
- `unlinked`: plans that serve no outcome.
- Bounds as in `state_for`, with a `more` count for each list.

**Tests (`project-state`'s):**
- `the_map_ties_each_plan_to_its_outcomes_and_parts_once`: a plan serving two outcomes is one plan
  with two ids.
- `the_map_counts_running_and_stuck_tasks`.
- `the_map_and_the_state_agree`: the same project's counts are equal in both (an `agreements` row).
- `a_draft_only_plan_is_on_the_map_with_no_tasks`.
- The route's test, and `cargo test -p shadows --test openapi`.

### F-202 · The State page opens on the map (level 1)

**Change:** in `web/src/app/project-state/`, a "Map | List" switch on the State page, the map first.
The map draws outcomes on the left, then plans in the order of their links. The side list holds parts
and vision items; choosing one highlights the plans it reaches and dims the rest. The present view
stays as "List". A project with no plans says what comes next, as today.

**Tests:** a plan with two outcomes is drawn once; choosing a part highlights its plans only; stuck is
said in words; every node is reachable by keyboard and has a name; List is unchanged.

### F-203 · From a plan to a task to its files (levels 2 and 3)

**Change:** a plan opens its graph in the same page, reusing `plan-graph.tsx` and `task-node.tsx`. A
task opens its neighbours and its files (B-325), with a link to the task page. The level and the
choice live in the URL, so a link and the Back button work.

**Tests:** the breadcrumb returns to the same choice; a reload keeps the level; a task with no attempt
shows its declared files; a removed plan's link says so.

## Slice 2

### B-328 · `Runs::file_history`: what a file is to the project's tasks

**Change:** `file_history(project, path)`, served at `GET /api/projects/{id}/file-history?path=…`:
- `declared_by`: the live tasks whose contract names the path, with its action.
- `may_write`: the attempt that holds a scope admitting it now, if any, and whether the path is
  uncommitted.
- `changed_by`: the attempts whose accepted commit changed it. One `git log --format=%H -- <path>`,
  matched against the recorded commits, so no `git show` for each attempt.
- `other_commits`: how many commits changed it that are no attempt's. The person's own, usually.

The owning part comes from the layout's folders, which `ProjectState` adds. A renamed file's older
history is not followed, and the read says so.

**Tests:** a file made by T1 and changed by T4 lists both in order; a running attempt's uncommitted
file; the person's commit is counted and not credited to a task; a path outside the project is
refused.

### F-204 · A file opens its history (level 4)

**Change:** the file panel, opened from level 3 and by typing a path into the State page's Where view.

**Tests:** each group's rows; a file no task knows says so; the panel opens from Where.

---

## Not in this plan

- **Which files import which, and which tests a change breaks.** `code_where` and the language
  servers answer symbols, not a whole project's graph. Codex named this "impact". It needs its own
  probe on a large project first.
- **Shadows acting on the map**, such as deciding by itself that T6 may go on while T5 waits. Task
  links already decide that. L4 keeps the folder clean, and L1 handles the limit.
- Editing from the map. It links to the page that edits.
- A 3D view.

## Done when

On Rasid, Mohammed opens State and, without opening a conversation, can say which plan serves which
outcome, what is stuck and why, and which files one task changed. While an executor runs on a test
project, its files appear on its task as it writes them.

## Open questions for Mohammed

1. **Order.** Proposed: L4, then L1, then L5's slice 1, then L3. L1 saves the most tokens. L5 before
   L3 means the Nabd rerun is watched on the map.
2. **The Plan map page.** Proposed: remove it once level 1 is accepted, and send its address to the
   State page. The other choice keeps both.
3. **What level 1 starts from.** Proposed: outcomes, because plans are tied to them directly. The
   other choice starts from the parts of the project, as the State list does now.
