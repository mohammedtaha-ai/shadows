//! A newer program opens the database an older one left.
use std::path::{Path, PathBuf};

use core_db::Storage;
use sqlx::SqlitePool;
use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

async fn pool(path: &Path) -> SqlitePool {
    let options = SqliteConnectOptions::new().filename(path);
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options.create_if_missing(true))
        .await
        .unwrap()
}

/// The database of a program that knew every migration but the last, with a provider in it.
async fn older(path: &Path) -> i64 {
    let mut known: Vec<_> = sqlx::migrate!("./migrations").iter().cloned().collect();
    known.pop();
    let version = known.last().unwrap().version;
    let pool = pool(path).await;
    Migrator::with_migrations(known).run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO aylul_provider
         (slug,name,base_url,models,context_window,created_at,updated_at)
         VALUES ('existing', 'Existing', 'https://example.test',
         '[\"model\"]', 200000, '2026-10-19', '2026-10-19')",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
    version
}

/// The migration a database stands at, and the providers in it.
async fn holds(path: &Path) -> (i64, i64) {
    let pool = pool(path).await;
    let version = sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations");
    let version = version.fetch_one(&pool).await.unwrap();
    let providers = sqlx::query_scalar("SELECT COUNT(*) FROM aylul_provider");
    let providers = providers.fetch_one(&pool).await.unwrap();
    pool.close().await;
    (version, providers)
}

fn copies(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = (std::fs::read_dir(folder).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().contains(".at-"))
        .collect();
    found.sort();
    found
}

#[tokio::test]
async fn an_upgrade_leaves_a_copy_of_the_database_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("مشاريعي.sqlite3");
    let version = older(&path).await;

    Storage::open(&path).await.unwrap().close().await.unwrap();
    let copy = folder
        .path()
        .join(format!("مشاريعي.sqlite3.at-{version:04}"));
    assert_eq!(copies(folder.path()), std::slice::from_ref(&copy));
    assert_eq!(holds(&copy).await, (version, 1));
    assert!(holds(&path).await.0 > version);

    // Nothing left to upgrade: the copy of the older one stays as it is.
    let made = std::fs::metadata(&copy).unwrap().modified().unwrap();
    Storage::open(&path).await.unwrap().close().await.unwrap();
    assert_eq!(copies(folder.path()), std::slice::from_ref(&copy));
    assert_eq!(std::fs::metadata(&copy).unwrap().modified().unwrap(), made);
}

#[tokio::test]
async fn an_upgrade_that_cannot_be_copied_first_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("shadows.sqlite3");
    let version = older(&path).await;
    // A folder where the copy is written stands in for a disk that refuses it.
    std::fs::create_dir(folder.path().join("shadows.sqlite3.at-unfinished")).unwrap();

    let error = Storage::open(&path)
        .await
        .err()
        .expect("no copy, no upgrade");
    assert!(error.to_string().contains("nothing was changed"), "{error}");
    assert_eq!(holds(&path).await, (version, 1));
}

#[tokio::test]
async fn only_the_latest_copies_stay_and_nothing_else_is_removed() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("shadows.sqlite3");
    let version = older(&path).await;
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    for (day, name) in ["at-0007", "at-0009", "at-0008", "at-home"]
        .iter()
        .enumerate()
    {
        let file = std::fs::File::create(folder.path().join(format!("shadows.sqlite3.{name}")));
        let day = std::time::Duration::from_secs(60 * day as u64);
        file.unwrap().set_modified(long_ago + day).unwrap();
    }

    Storage::open(&path).await.unwrap().close().await.unwrap();
    let made = format!("at-{version:04}");
    let expected = ["at-0008", "at-0009", &made, "at-home"];
    let expected = expected.map(|name| folder.path().join(format!("shadows.sqlite3.{name}")));
    assert_eq!(copies(folder.path()), expected);
}
