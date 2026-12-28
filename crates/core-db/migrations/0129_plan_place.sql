-- Where a plan's work stands: its branch, the branch it came from and the folder its
-- executors work in. A plan amended after its merge gets a new place; a task the person gave a
-- branch of its own has its own.
CREATE TABLE plan_place (
    id          TEXT PRIMARY KEY,
    project_id  TEXT NOT NULL REFERENCES project(id) ON DELETE RESTRICT,
    plan_id     TEXT NOT NULL,
    -- The version whose task opened it.
    workflow_id TEXT NOT NULL,
    -- The task whose own branch this is; 0 for the plan's.
    task        INTEGER NOT NULL DEFAULT 0,
    -- 1 for the plan's first place, then one more each.
    number      INTEGER NOT NULL,
    branch      TEXT NOT NULL,
    base        TEXT NOT NULL,
    base_sha    TEXT NOT NULL,
    folder      TEXT NOT NULL,
    -- The top of the git worktree; none when it is the project's own folder.
    worktree    TEXT NULL,
    state       TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open','merging','merged','closed')),
    -- The worktree is prepared by this very setup script.
    setup       TEXT NULL,
    -- What stands in the way, for the person; none when nothing does.
    note        TEXT NULL,
    -- The executors Shadows sent in a row to mend a conflict or a failed check.
    repairs     INTEGER NOT NULL DEFAULT 0,
    -- The person said to merge it although a check did not pass.
    anyway      INTEGER NOT NULL DEFAULT 0 CHECK (anyway IN (0,1)),
    merged_sha  TEXT NULL,
    -- A folder kept after the end because it held uncommitted work.
    kept        TEXT NULL,
    created_at  TEXT NOT NULL,
    ended_at    TEXT NULL,
    CHECK ((state IN ('merged','closed')) = (ended_at IS NOT NULL)),
    UNIQUE (plan_id, number)
);
CREATE UNIQUE INDEX plan_place_open ON plan_place(plan_id, task) WHERE ended_at IS NULL;
-- One plan at a time in the project's own folder.
CREATE UNIQUE INDEX plan_place_own_folder ON plan_place(project_id)
    WHERE ended_at IS NULL AND worktree IS NULL;

-- What the person chose for a project's plans; no row means the defaults.
CREATE TABLE project_branching (
    project_id    TEXT PRIMARY KEY REFERENCES project(id) ON DELETE RESTRICT,
    plan_branches INTEGER NOT NULL CHECK (plan_branches IN (0,1)),
    squash        INTEGER NOT NULL CHECK (squash IN (0,1)),
    -- A pull request for each plan where the project is on GitHub.
    pull_requests INTEGER NOT NULL CHECK (pull_requests IN (0,1)),
    auto_merge    INTEGER NOT NULL CHECK (auto_merge IN (0,1)),
    updated_at    TEXT NOT NULL
);

-- What was chosen for one plan.
CREATE TABLE plan_branching (
    plan_id         TEXT PRIMARY KEY,
    -- None follows the project.
    auto_merge      INTEGER NULL CHECK (auto_merge IN (0,1)),
    -- Always in a folder of its own, for a plan that moves many files.
    separate_folder INTEGER NOT NULL DEFAULT 0 CHECK (separate_folder IN (0,1)),
    -- The tasks with a branch of their own.
    own_tasks_json  TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(own_tasks_json)),
    -- The pull request's words when the Planner wrote them.
    title           TEXT NULL,
    body            TEXT NULL,
    updated_at      TEXT NOT NULL
);

-- The place an attempt worked in; none for one that committed on the open branch.
ALTER TABLE run_attempts ADD COLUMN place_id TEXT NULL REFERENCES plan_place(id);
-- What Shadows sent the attempt to mend on the plan's branch, its task being done.
ALTER TABLE run_attempts ADD COLUMN repair TEXT NULL
    CHECK (repair IN ('conflict','checks','comments'));
CREATE INDEX run_attempts_place ON run_attempts(place_id);

-- The folder an executor's session opens in when it is not the project's own.
ALTER TABLE planning_thread ADD COLUMN folder TEXT NULL;
