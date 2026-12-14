CREATE TABLE native_access_skill_off(
    project_id TEXT NOT NULL,
    cli TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    skill_key TEXT NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('planner','ui_ux')),
    skill_revision TEXT NOT NULL,
    plugin_key TEXT NOT NULL,
    PRIMARY KEY(project_id, cli, profile_id, skill_key, role)
) STRICT;
