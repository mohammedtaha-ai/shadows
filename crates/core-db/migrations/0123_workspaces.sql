-- A work's own folder and branch, and how its result reaches the person's branch. The files are
-- in Git and on the disk: these rows say what Shadows made there and which step it was in.
CREATE TABLE workspace (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES project(id),
    -- Made in this order: a work stands only on works made before it.
    number INTEGER NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('task', 'thread')),
    owner_key TEXT NOT NULL,
    -- The repository's common folder. Everything that moves in one repository waits its turn.
    repository TEXT NOT NULL,
    -- The top of the person's own checkout, and the project's place below it.
    project_top TEXT NOT NULL,
    prefix TEXT NOT NULL,
    -- The top of the folder Shadows made.
    top TEXT NOT NULL,
    branch TEXT NOT NULL,
    base TEXT NOT NULL,
    result TEXT,
    result_tree TEXT,
    state TEXT NOT NULL CHECK (state IN ('opening', 'open', 'ready', 'applying', 'applied',
        'undone', 'rejected', 'deleted')),
    reason_json TEXT,
    -- The commit that holds the result in the person's branch; null once it is undone.
    applied_commit TEXT,
    -- The command that began to delete it, kept until the folder is gone.
    deleting_json TEXT,
    kept_ref TEXT,
    kept_files INTEGER NOT NULL DEFAULT 0,
    kept_commits INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (project_id, number)
);

CREATE UNIQUE INDEX workspace_live_owner ON workspace (owner_kind, owner_key)
    WHERE state IN ('opening', 'open', 'ready', 'applying');
CREATE INDEX workspace_owner ON workspace (owner_kind, owner_key, number);
CREATE UNIQUE INDEX workspace_top ON workspace (top);

CREATE TABLE workspace_stands_on (
    workspace_id TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
    on_id TEXT NOT NULL REFERENCES workspace(id),
    PRIMARY KEY (workspace_id, on_id)
);

-- Who wrote each commit of a work. An agent commits under the person's Git name, so the commit
-- itself does not say.
CREATE TABLE workspace_commit (
    workspace_id TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
    commit_sha TEXT NOT NULL,
    writer TEXT NOT NULL CHECK (writer IN ('agent', 'person')),
    name TEXT,
    PRIMARY KEY (workspace_id, commit_sha)
);

-- One move of the person's branch, made aside first. `applying` is written before Git runs, so
-- a start after a crash knows which commit to look for and which files may be half changed.
CREATE TABLE workspace_move (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES project(id),
    kind TEXT NOT NULL CHECK (kind IN ('apply', 'undo')),
    repository TEXT NOT NULL,
    project_top TEXT NOT NULL,
    branch TEXT NOT NULL,
    head TEXT NOT NULL,
    commit_sha TEXT NOT NULL,
    tree TEXT NOT NULL,
    -- Each work with its result and the commit that brings it, in order.
    steps_json TEXT NOT NULL,
    -- The folders that were not there before the move: only these go when it is taken back.
    new_folders_json TEXT NOT NULL DEFAULT '[]',
    -- The throwaway folder that holds the combined files, when one was asked for.
    folder TEXT,
    command_json TEXT,
    state TEXT NOT NULL CHECK (state IN ('prepared', 'applying', 'applied', 'dropped')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX workspace_move_state ON workspace_move (state, repository);

-- Where the agent writes. `mode` has no CHECK: a value this version cannot read is shown as such
-- and counts as the strictest mode.
CREATE TABLE work_mode (
    scope_kind TEXT NOT NULL CHECK (scope_kind IN ('default', 'project', 'role', 'work')),
    project_id TEXT NOT NULL,
    scope_key TEXT NOT NULL,
    mode TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (scope_kind, project_id, scope_key)
);

-- What the person wrote for a project: when a result may apply by itself, and which ignored
-- files a new workspace gets a copy of.
CREATE TABLE work_project (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES project(id),
    policy_json TEXT,
    carry_json TEXT,
    updated_at TEXT NOT NULL
);

-- The person's permission for one agent to write in their own folder.
CREATE TABLE direct_grant (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES project(id),
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('task', 'thread')),
    owner_key TEXT NOT NULL,
    agent TEXT NOT NULL,
    paths_json TEXT NOT NULL,
    -- Null when it ends with the work.
    ends_at TEXT,
    granted_at TEXT NOT NULL,
    ended_at TEXT
);

CREATE INDEX direct_grant_owner ON direct_grant (owner_kind, owner_key, granted_at);
