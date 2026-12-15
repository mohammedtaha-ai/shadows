use serde_json::{Value, json};
use shadows_core::testing::acp;

#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/native.rs"]
mod native;

const MARKET: &str = "/api/extensions/native/codex";

fn access_path(project: &shadows_core::ProjectId) -> String {
    format!("/api/projects/{project}/native-access/codex")
}

fn edit(id: &str, access: &Value, changes: Vec<Value>) -> Value {
    json!({
        "command_id": id,
        "expected_revision": access["revision"],
        "expected_profile": access["profile_id"],
        "changes": changes,
    })
}

fn decision(item: &Value, role: &str, enabled: bool) -> Value {
    json!({
        "item_key": item["key"],
        "item_revision": item["revision"],
        "role": role,
        "enabled": enabled,
    })
}

async fn installed(app: &app::App) -> Value {
    let reviewed = native::review(app, MARKET, "install", "prepare-install").await;
    let (status, receipt) =
        app::call(app, "POST", &format!("{MARKET}/changes"), Some(reviewed)).await;
    assert_eq!((status, &receipt["state"]), (200, &json!("succeeded")));
    let (_, page) = app::call(app, "GET", &format!("{MARKET}?tab=installed"), None).await;
    page["items"][0].clone()
}

async fn read(app: &app::App, path: &str) -> Value {
    let (status, response) = app::call(app, "GET", path, None).await;
    assert_eq!(status, 200, "{response}");
    response
}

fn rule_for<'a>(access: &'a Value, item: &Value, role: &str) -> &'a Value {
    access["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["item"]["key"] == item["key"] && r["role"] == role)
        .expect("a rule for the item and role")
}

/// A skill inside this installed plugin.
fn child_of(access: &Value, item: &Value) -> Value {
    access["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["item"]["parent_key"] == item["key"] && r["item"]["kind"] == "skill")
        .expect("a rule for the child")["item"]
        .clone()
}

async fn change(app: &app::App, action: &str, id: &str) {
    let reviewed = native::review(app, MARKET, action, id).await;
    let (status, receipt) =
        app::call(app, "POST", &format!("{MARKET}/changes"), Some(reviewed)).await;
    assert_eq!((status, &receipt["state"]), (200, &json!("succeeded")));
}

#[tokio::test]
async fn access_is_atomic_and_replay_precedes_inventory() {
    let dir = tempfile::tempdir().unwrap();
    let app = native::changes(dir.path(), "normal").await;
    let path = access_path(&app.project);
    let initial = read(&app, &path).await;
    let item = installed(&app).await;
    let (other_project, _) = app::other_project(&app).await;
    let allow = decision(&item, "ui_ux", true);
    let blocked = decision(&child_of(&read(&app, &path).await, &item), "ui_ux", true);
    let request = edit("first", &initial, vec![allow.clone()]);
    let first = app::call(&app, "PUT", &path, Some(request.clone())).await;
    assert_eq!(first.0, 200, "{}", first.1);
    assert_eq!(first.1["revision"], 1);
    let stale = edit("stale", &initial, vec![allow.clone()]);
    assert_eq!(app::call(&app, "PUT", &path, Some(stale)).await.0, 409);
    let active = read(&app, &path).await;
    assert_eq!(active["saved"].as_array().unwrap().len(), 1);
    let other_path = access_path(&other_project);
    let independent = read(&app, &other_path).await;
    let mixed = edit("mixed", &independent, vec![allow, blocked]);
    assert_eq!(
        app::call(&app, "PUT", &other_path, Some(mixed)).await.0,
        422
    );
    assert_eq!(read(&app, &other_path).await["saved"], json!([]));
    std::fs::remove_file(dir.path().join("codex/scenario")).unwrap();
    assert_eq!(app::call(&app, "PUT", &path, Some(request)).await, first);
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn plugin_decision_stays_revocable_offline() {
    let dir = tempfile::tempdir().unwrap();
    let app = native::changes(dir.path(), "normal").await;
    let path = access_path(&app.project);
    let item = installed(&app).await;
    let access = read(&app, &path).await;
    let grant = edit("grant", &access, vec![decision(&item, "ui_ux", true)]);
    assert_eq!(app::call(&app, "PUT", &path, Some(grant)).await.0, 200);
    app::shut_down_app(app).await;

    let app = native::changes(dir.path(), "offline").await;
    let path = access_path(&app.project);
    let offline = read(&app, &path).await;
    assert_eq!(offline["complete"], false);
    assert_eq!(offline["rules"], json!([]));
    assert_eq!(
        offline["saved"],
        json!([{
            "item_key":item["key"], "item_revision":item["revision"], "role":"ui_ux",
            "skills_off":[],
        }]),
    );
    let writes_before = std::fs::read(dir.path().join("codex/writes")).unwrap();
    let wrong_role = edit(
        "wrong-role",
        &offline,
        vec![decision(&item, "planner", false)],
    );
    assert_eq!(app::call(&app, "PUT", &path, Some(wrong_role)).await.0, 409);
    let revoke = edit("revoke", &offline, vec![decision(&item, "ui_ux", false)]);
    let first = app::call(&app, "PUT", &path, Some(revoke.clone())).await;
    assert_eq!(first.0, 200, "{}", first.1);
    assert_eq!(first.1["revision"], 2);
    assert_eq!(app::call(&app, "PUT", &path, Some(revoke)).await, first);
    assert_eq!(read(&app, &path).await["saved"], json!([]));
    assert_eq!(
        std::fs::read(dir.path().join("codex/writes")).unwrap(),
        writes_before
    );
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn a_reinstalled_package_keeps_a_saved_grant_blocked() {
    let dir = tempfile::tempdir().unwrap();
    let app = native::changes(dir.path(), "normal").await;
    let path = access_path(&app.project);
    let item = installed(&app).await;
    let initial = read(&app, &path).await;
    let grant = edit("grant", &initial, vec![decision(&item, "ui_ux", true)]);
    assert_eq!(app::call(&app, "PUT", &path, Some(grant)).await.0, 200);
    let active = read(&app, &path).await;
    let rule = rule_for(&active, &item, "ui_ux");
    assert_eq!(
        (rule["scope"].as_str(), rule["enabled"].as_bool()),
        (Some("agent"), Some(true))
    );
    change(&app, "remove", "remove-1").await;
    change(&app, "install", "install-2").await;
    let (_, page) = app::call(&app, "GET", &format!("{MARKET}?tab=installed"), None).await;
    let reinstalled = page["items"][0].clone();
    assert_eq!(reinstalled["key"], item["key"]);
    assert_eq!(reinstalled["revision"], item["revision"]);

    let mut observer = shadows_core::testing::DatabaseWrites::observe(&app.storage)
        .await
        .unwrap();
    let before = observer.version().await.unwrap();
    let stale = read(&app, &path).await;
    assert_eq!(observer.version().await.unwrap(), before);
    drop(observer);
    assert_eq!(stale["revision"], 1);
    assert_eq!(
        stale["saved"],
        json!([{"item_key":item["key"],"item_revision":item["revision"],"role":"ui_ux",
            "skills_off":[]}])
    );
    let rule = rule_for(&stale, &item, "ui_ux");
    assert_eq!(
        (rule["scope"].as_str(), rule["enabled"].as_bool()),
        (Some("blocked"), Some(false))
    );
    assert!(
        stale["rules"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| !r["enabled"].as_bool().unwrap())
    );

    let regrant = edit(
        "regrant",
        &stale,
        vec![decision(&reinstalled, "ui_ux", true)],
    );
    assert_eq!(app::call(&app, "PUT", &path, Some(regrant)).await.0, 409);
    let revoke = edit("revoke", &stale, vec![decision(&item, "ui_ux", false)]);
    assert_eq!(app::call(&app, "PUT", &path, Some(revoke)).await.0, 200);
    let cleared = read(&app, &path).await;
    assert_eq!(
        (cleared["revision"].as_i64(), &cleared["saved"]),
        (Some(2), &json!([]))
    );
    let fresh = edit(
        "fresh",
        &cleared,
        vec![decision(&reinstalled, "ui_ux", true)],
    );
    assert_eq!(app::call(&app, "PUT", &path, Some(fresh)).await.0, 200);
    assert!(
        rule_for(&read(&app, &path).await, &item, "ui_ux")["enabled"]
            .as_bool()
            .unwrap()
    );
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn one_revision_takes_one_batch_and_one_id_takes_one_payload() {
    let dir = tempfile::tempdir().unwrap();
    let app = native::changes(dir.path(), "normal").await;
    let path = access_path(&app.project);
    let item = installed(&app).await;
    let initial = read(&app, &path).await;
    let allow = decision(&item, "ui_ux", true);

    let (other, _) = app::other_project(&app).await;
    let other_path = access_path(&other);
    let other_initial = read(&app, &other_path).await;
    let request = edit("same", &other_initial, vec![allow.clone()]);
    assert_eq!(
        app::call(&app, "PUT", &other_path, Some(request.clone()))
            .await
            .0,
        200
    );
    let mut changed = request;
    changed["changes"][0]["enabled"] = json!(false);
    assert_eq!(
        app::call(&app, "PUT", &other_path, Some(changed)).await.0,
        409
    );
    assert_eq!(read(&app, &other_path).await["revision"], 1);

    let (left, right) = tokio::join!(
        app::call(
            &app,
            "PUT",
            &path,
            Some(edit("tab-a", &initial, vec![allow.clone()]))
        ),
        app::call(
            &app,
            "PUT",
            &path,
            Some(edit("tab-b", &initial, vec![allow]))
        ),
    );
    let mut statuses = [left.0, right.0];
    statuses.sort();
    assert_eq!(statuses, [200, 409]);
    let current = read(&app, &path).await;
    assert_eq!(current["revision"], 1);
    let same_id = edit("same", &current, vec![decision(&item, "ui_ux", false)]);
    assert_eq!(app::call(&app, "PUT", &path, Some(same_id)).await.0, 200);
    assert_eq!(read(&app, &path).await["revision"], 2);
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn a_replay_answers_after_the_project_is_removed() {
    let dir = tempfile::tempdir().unwrap();
    let app = native::changes(dir.path(), "normal").await;
    let item = installed(&app).await;
    let project = shadows_core::testing::create_project(
        &app.storage,
        &app::ctx("third-project", "project.create"),
        "third",
        "Third",
        &shadows_core::testing::ProjectDirectory::resolve(dir.path()).unwrap(),
        &shadows_agent::policy::default_modes(),
    )
    .await
    .unwrap()
    .id;
    let path = access_path(&project);
    let initial = read(&app, &path).await;
    let request = edit("kept", &initial, vec![decision(&item, "ui_ux", true)]);
    let first = app::call(&app, "PUT", &path, Some(request.clone())).await;
    assert_eq!(first.0, 200, "{}", first.1);
    let removed = app::call(
        &app,
        "DELETE",
        &format!("/api/projects/{project}?command_id=remove-third"),
        None,
    )
    .await;
    assert_eq!(removed.0, 200, "{}", removed.1);
    assert_eq!(app::call(&app, "PUT", &path, Some(request)).await, first);
    let new_command = edit(
        "after-removal",
        &initial,
        vec![decision(&item, "ui_ux", true)],
    );
    assert_eq!(
        app::call(&app, "PUT", &path, Some(new_command)).await.0,
        404
    );
    assert_eq!(app::call(&app, "GET", &path, None).await.0, 404);
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn a_malformed_delta_is_refused_and_the_plugin_switch_stays_closed() {
    let dir = tempfile::tempdir().unwrap();
    let app = native::changes(dir.path(), "normal").await;
    let path = access_path(&app.project);
    let item = installed(&app).await;
    let initial = read(&app, &path).await;
    let allow = decision(&item, "ui_ux", true);
    let duplicate = vec![
        allow.clone(),
        decision(&child_of(&initial, &item), "ui_ux", true),
    ];
    let many: Vec<_> = (0..101)
        .map(|i| {
            json!({"item_key":format!("{i:064x}"),"item_revision":item["revision"],
                "role":if i % 2 == 0 {"planner"} else {"ui_ux"},"enabled":true})
        })
        .collect();
    let mut forged = allow.clone();
    forged["item_revision"] = json!("../etc");
    for (id, changes) in [
        ("empty", vec![]),
        ("duplicate", vec![allow.clone(), allow.clone()]),
        ("same-pair", duplicate),
        ("many", many),
        ("forged", vec![forged]),
    ] {
        let refused = app::call(&app, "PUT", &path, Some(edit(id, &initial, changes))).await;
        assert_eq!(refused.0, 422, "{id}: {}", refused.1);
    }
    assert_eq!(read(&app, &path).await["revision"], 0);

    let switch = format!(
        "/api/projects/{}/planner-extensions/plugin/{}",
        app.project,
        item["key"].as_str().unwrap()
    );
    let refused = app::call(
        &app,
        "PUT",
        &switch,
        Some(json!({"command_id":"switch","enabled":true})),
    )
    .await;
    assert_eq!(refused.0, 400, "{}", refused.1);
    let library = read(
        &app,
        &format!("/api/projects/{}/planner-extensions", app.project),
    )
    .await;
    assert_eq!(library["plugins"], json!([]));
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn only_proved_rows_are_grantable() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("codex");
    let fake = shadows_core::testing::fake_acp_path();
    for (root, meta) in [
        (dir.path(), ".claude-plugin"),
        (home.as_path(), ".codex-plugin"),
    ] {
        let kit = root.join(if root == dir.path() {
            "plugins/cache/a/kit/1"
        } else {
            "plugins/cache/personal/kit/1"
        });
        std::fs::create_dir_all(kit.join(meta)).unwrap();
        std::fs::write(root.join("scenario"), "inventory").unwrap();
        std::fs::write(kit.join(meta).join("plugin.json"), r#"{"name":"kit"}"#).unwrap();
        std::fs::write(kit.join(".mcp.json"), r#"{"mcpServers":{"docs":{}}}"#).unwrap();
        std::fs::create_dir_all(kit.join("skills/layout")).unwrap();
        std::fs::write(
            kit.join("skills/layout/SKILL.md"),
            "---\nname: layout\n---\nLayout",
        )
        .unwrap();
    }
    // A package with no SKILL.md and no manifest, as Claude Code's LSP plugins are.
    let bare = dir.path().join("plugins/cache/a/bare/1");
    std::fs::create_dir_all(&bare).unwrap();
    std::fs::write(bare.join("README.md"), "Language server").unwrap();
    std::fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
    // A remote Codex install the profile's cache records; the installed read
    // never waits on the remote catalog to list it.
    let remote = home.join("plugins/cache/openai-curated-remote/visualize");
    std::fs::create_dir_all(remote.join("1.0/.codex-plugin")).unwrap();
    std::fs::write(
        remote.join(".codex-remote-plugin-install.json"),
        r#"{"schema_version":1,"remote_plugin_id":"plugin_visualize"}"#,
    )
    .unwrap();
    std::fs::write(
        remote.join("1.0/.codex-plugin/plugin.json"),
        r#"{"name":"visualize","version":"1.0","skills":"./skills/"}"#,
    )
    .unwrap();
    std::fs::create_dir_all(remote.join("1.0/skills/chart")).unwrap();
    std::fs::write(
        remote.join("1.0/skills/chart/SKILL.md"),
        "---\nname: chart\n---\nChart",
    )
    .unwrap();
    let profiles = shadows_core::NativeProfiles::new(fake.clone(), Some((fake, home)))
        .with_claude_home(dir.path().to_owned());
    let app = app::test_app_with_native(dir.path(), profiles).await;
    let named = |access: &Value, name: &str| -> Vec<Value> {
        let rules = access["rules"].as_array().unwrap();
        let found = rules.iter().filter(|r| r["item"]["name"] == name);
        found.filter(|r| r["role"] == "planner").cloned().collect()
    };
    let codex = read(&app, &access_path(&app.project)).await;
    let visualize = named(&codex, "visualize");
    assert_eq!(visualize.len(), 1, "{codex}");
    assert_eq!(visualize[0]["item"]["installed"], true);
    assert_eq!(visualize[0]["item"]["version"], "1.0");
    assert_eq!(named(&codex, "chart").len(), 1, "{codex}");
    // A remote install is isolated per session on the proved Codex rows.
    let rules = codex["rules"].as_array().unwrap();
    for rule in rules.iter().filter(|r| r["item"]["name"] == "visualize") {
        assert_eq!(rule["scope"], "agent", "{rule}");
    }
    let claude = format!("/api/projects/{}/native-access/claude-code", app.project);
    let claude = read(&app, &claude).await;
    let team = named(&claude, "team");
    assert_eq!(team.len(), 1, "only this project's install: {claude}");
    assert_eq!(team[0]["scope"], "provider");
    let bare = named(&claude, "bare");
    assert_eq!(bare[0]["scope"], "blocked");
    assert_eq!(bare[0]["reason"], "This plugin has no skills to grant.");
    for cli in ["codex", "claude-code"] {
        let url = format!("/api/projects/{}/native-access/{cli}", app.project);
        let access = read(&app, &url).await;
        for role in ["planner", "ui_ux"] {
            for (name, scope) in [("kit", "agent"), ("layout", "blocked"), ("docs", "blocked")] {
                let rule = access["rules"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| {
                        r["role"] == role
                            && r["item"]["name"] == name
                            && r["item"]["marketplace"] != "b"
                    })
                    .unwrap_or_else(|| panic!("{cli} {role} {name}: {access}"));
                assert_eq!(rule["scope"], scope, "{rule}");
            }
        }
    }
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn plugin_children_need_parent_approval() {
    let dir = tempfile::tempdir().unwrap();
    let app = native::changes(dir.path(), "normal").await;
    let path = access_path(&app.project);
    let _ = installed(&app).await;
    let access = read(&app, &path).await;
    let child = &access["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["item"]["kind"] == "skill")
        .unwrap()["item"];
    let request = edit("direct", &access, vec![decision(child, "planner", true)]);
    assert_eq!(app::call(&app, "PUT", &path, Some(request)).await.0, 422);
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn plugin_revision_change_requires_revoking_old_exclusions() {
    let dir = tempfile::tempdir().unwrap();
    let app = native::changes(dir.path(), "normal").await;
    let path = access_path(&app.project);
    let _ = installed(&app).await;
    let access = read(&app, &path).await;
    let items = access["rules"].as_array().unwrap();
    let plugin = &items
        .iter()
        .find(|r| r["item"]["kind"] == "plugin")
        .unwrap()["item"];
    let child = &items.iter().find(|r| r["item"]["kind"] == "skill").unwrap()["item"];
    let send = async |id: &str, item: &Value, enabled: bool| {
        let request = edit(
            id,
            &read(&app, &path).await,
            vec![decision(item, "planner", enabled)],
        );
        app::call(&app, "PUT", &path, Some(request)).await.0
    };
    assert_eq!(send("allow", plugin, true).await, 200);
    assert_eq!(send("exclude", child, false).await, 200);
    std::fs::write(
        dir.path()
            .join("codex/plugins/cache/personal/layout/1/skills/layout/SKILL.md"),
        "---\nname: layout\n---\nchanged",
    )
    .unwrap();
    // The catalog still holds the old revision. Restoring it must re-read the provider.
    assert_eq!(send("restore-old", child, true).await, 409);
    let fresh = read(&app, &path).await;
    let updated = &rule_for(&fresh, plugin, "planner")["item"];
    assert_ne!(updated["revision"], plugin["revision"]);
    assert_eq!(send("replace", updated, true).await, 409);
    assert_eq!(send("remove", plugin, false).await, 200);
    assert_eq!(send("fresh", updated, true).await, 200);
    let after = read(&app, &path).await;
    assert_eq!(after["saved"][0]["skills_off"], json!([]));
    assert_eq!(rule_for(&after, child, "planner")["enabled"], true);
    app::shut_down_app(app).await;
}
