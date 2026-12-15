use sqlx::Connection;

#[tokio::test]
async fn legacy_designers_keep_role_after_parent_removal() {
    let mut db = sqlx::SqliteConnection::connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::raw_sql(
        "CREATE TABLE planning_thread(id TEXT PRIMARY KEY,
        kind TEXT, profile TEXT, harness_kind TEXT,
        design_offer_id TEXT, design_parent_thread_id TEXT, removed_at TEXT);
    INSERT INTO planning_thread VALUES
        ('parent','planning',NULL,'codex',NULL,NULL,'removed'),
        ('child','planning',NULL,'claude-code','offer','parent',NULL),
        ('exec','executor',NULL,'codex',NULL,NULL,NULL),
        ('agent','planning','profile','aylul',NULL,NULL,NULL);",
    )
    .execute(&mut db)
    .await
    .unwrap();
    for migration in sqlx::migrate!("./migrations")
        .iter()
        .filter(|m| m.version == 94)
    {
        sqlx::raw_sql(migration.sql.clone())
            .execute(&mut db)
            .await
            .unwrap();
    }
    let rows: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT id,agent_role FROM planning_thread ORDER BY id")
            .fetch_all(&mut db)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![
            ("agent".into(), None),
            ("child".into(), Some("ui_ux".into())),
            ("exec".into(), None),
            ("parent".into(), Some("planner".into()))
        ]
    );
}
