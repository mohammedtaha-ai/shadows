CREATE TABLE native_access_revision(
    project_id TEXT NOT NULL,
    cli TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY(project_id, cli, profile_id)
) STRICT;

CREATE TABLE native_extension_access(
    project_id TEXT NOT NULL,
    cli TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('planner','ui_ux')),
    item_revision TEXT NOT NULL,
    package_key TEXT NOT NULL,
    generation INTEGER NOT NULL,
    PRIMARY KEY(project_id, cli, profile_id, item_key, role)
) STRICT;

CREATE TABLE native_package_generation(
    cli TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    package_key TEXT NOT NULL,
    generation INTEGER NOT NULL,
    PRIMARY KEY(cli, profile_id, package_key)
) STRICT;
