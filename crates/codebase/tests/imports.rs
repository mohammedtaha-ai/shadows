//! Which file an import names, in projects laid out as people lay them out.

use std::path::Path;
use std::sync::Arc;

use codebase::Codebase;
use core_db::Storage;
use core_projects::Projects;

/// `path:line -> target`, one per import that names a file of the project, and how
/// many named none.
async fn uses(files: &[(&str, &str)]) -> (Vec<String>, u32) {
    let (dir, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    for (path, text) in files {
        let full = dir.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }
    let storage = Arc::new(Storage::open(&db.path().join("s.sqlite3")).await.unwrap());
    let projects = Projects::new(storage.clone());
    let folder: &Path = dir.path();
    let project = projects
        .create("c".into(), "demo", "Demo", folder.to_str().unwrap())
        .await
        .unwrap()
        .id;
    let code = Codebase::new(storage, projects);
    code.scan_for_test(&project).await.unwrap();
    let read = code.imports(&project).await.unwrap();
    let found = read
        .found
        .iter()
        .map(|u| format!("{}:{} -> {}", u.path, u.line, u.targets.join(" ")))
        .collect();
    (found, read.unresolved)
}

#[tokio::test]
async fn a_script_is_found_by_its_path_its_alias_and_its_package() {
    let (found, unresolved) = uses(&[
        (
            "web/tsconfig.json",
            "{ // the app's\n \"extends\": \"./tsconfig.base.json\", }",
        ),
        (
            "web/tsconfig.base.json",
            r##"{"compilerOptions":{"paths":{"#data/*":["./src/data/*"]}}}"##,
        ),
        (
            "web/src/screens/home.tsx",
            "import { api } from '#data/api'\nimport { Button } from '@/ui'\n\
             import x from '../data/api.js'\nimport { useState } from 'react'\n\
             import { log } from '@acme/log'\nimport './home.css'\n",
        ),
        ("web/src/screens/home.css", ".a {}"),
        ("web/src/screens/home.test.tsx", "import '../data/api'"),
        ("web/src/data/api.ts", "export const api = 1"),
        ("web/src/ui/index.ts", "export * from './button'"),
        ("web/src/ui/button.tsx", "export const Button = 1"),
        ("libs/log/package.json", r#"{"name":"@acme/log"}"#),
        ("libs/log/src/index.ts", "export const log = 1"),
    ])
    .await;
    assert_eq!(
        found,
        [
            "web/src/screens/home.tsx:1 -> web/src/data/api.ts",
            "web/src/screens/home.tsx:2 -> web/src/ui/index.ts",
            "web/src/screens/home.tsx:5 -> libs/log/src/index.ts",
            "web/src/screens/home.tsx:6 -> web/src/screens/home.css",
            "web/src/ui/index.ts:1 -> web/src/ui/button.tsx",
        ]
    );
    assert_eq!(unresolved, 1, "react is no file here");
}

#[tokio::test]
async fn a_rust_name_is_followed_to_the_file_that_defines_it() {
    let (found, _) = uses(&[
        ("a/Cargo.toml", "[package]\nname = \"shop-core\"\n"),
        (
            "a/src/lib.rs",
            "mod store;\nmod model;\npub use model::*;\npub use store::Store;\n",
        ),
        ("a/src/model.rs", "pub struct Order;"),
        (
            "a/src/store/mod.rs",
            "mod rows;\nuse super::model::Order;\npub struct Store;",
        ),
        (
            "a/src/store/rows.rs",
            "use crate::Order;\nuse super::Store;\nuse serde::Serialize;\n",
        ),
        ("b/Cargo.toml", "[package]\nname = \"shop\"\n"),
        (
            "b/src/main.rs",
            "fn main() { shop_core::Store::open(); shop_core::missing(); }",
        ),
    ])
    .await;
    assert_eq!(
        found,
        [
            "a/src/lib.rs:3 -> a/src/model.rs",
            "a/src/lib.rs:4 -> a/src/store/mod.rs",
            "a/src/store/mod.rs:2 -> a/src/model.rs",
            "a/src/store/rows.rs:1 -> a/src/model.rs",
            "a/src/store/rows.rs:2 -> a/src/store/mod.rs",
            "b/src/main.rs:1 -> a/src/store/mod.rs",
        ]
    );
}

#[tokio::test]
async fn the_other_languages_are_found_by_their_own_rules() {
    let (found, _) = uses(&[
        (
            "composer.json",
            r#"{"autoload":{"psr-4":{"App\\":"app/"}}}"#,
        ),
        (
            "app/Http/UserController.php",
            "<?php\nnamespace App\\Http;\nuse App\\Models\\User;\nuse Illuminate\\Http\\Request;\n",
        ),
        (
            "app/Models/User.php",
            "<?php\nnamespace App\\Models;\nclass User {}",
        ),
        ("go/go.mod", "module acme.io/shop // v1\n"),
        (
            "go/cmd/main.go",
            "package main\nimport \"acme.io/shop/data\"\nimport \"fmt\"\n",
        ),
        ("go/data/db.go", "package data"),
        ("py/shop/__init__.py", ""),
        (
            "py/shop/web.py",
            "from .data import db\nfrom shop.models import User\nimport logging\n",
        ),
        ("py/shop/data.py", "db = 1"),
        ("py/shop/logging.py", ""),
        ("py/shop/models/__init__.py", ""),
        (
            "jv/com/acme/web/Page.java",
            "package com.acme.web;\nimport com.acme.data.Users;\nimport java.util.List;\nclass Page {}",
        ),
        (
            "jv/com/acme/data/Users.java",
            "package com.acme.data;\npublic class Users {}",
        ),
        ("cs/Web/Page.cs", "using Acme.Data;\nusing System;\n"),
        (
            "cs/Data/Db.cs",
            "namespace Acme.Data;\npublic class Db {}",
        ),
        ("pubspec.yaml", "name: shop\n"),
        ("lib/a.dart", "import 'package:shop/b.dart';\n"),
        ("lib/b.dart", "class B {}"),
    ])
    .await;
    assert_eq!(
        found,
        [
            "app/Http/UserController.php:3 -> app/Models/User.php",
            "cs/Web/Page.cs:1 -> cs/Data/Db.cs",
            "go/cmd/main.go:2 -> go/data/db.go",
            "jv/com/acme/web/Page.java:2 -> jv/com/acme/data/Users.java",
            "lib/a.dart:1 -> lib/b.dart",
            "py/shop/web.py:1 -> py/shop/data.py",
            "py/shop/web.py:2 -> py/shop/models/__init__.py",
        ]
    );
}
