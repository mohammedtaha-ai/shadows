use serde_json::json;
use std::io::Write;

pub(super) fn respond() {
    if let Some(home) = std::env::var_os("CODEX_HOME") {
        return codex(std::path::PathBuf::from(home));
    }
    let args: Vec<_> = std::env::args().skip(2).collect();
    let dir = std::path::PathBuf::from(std::env::var_os("CLAUDE_CONFIG_DIR").unwrap());
    let mode = std::fs::read_to_string(dir.join("scenario")).unwrap();
    if mode.starts_with("change-") {
        return change(dir, mode, args, false);
    }
    if mode == "inventory" {
        let mut installed: Vec<_> = ["kit@a", "kit@b", "missing@a", "bare@a"]
            .into_iter()
            .map(|id| {
                let (name, market) = id.split_once('@').unwrap();
                let path = dir.join("plugins/cache").join(market).join(name).join("1");
                json!({"id":id,"version":"1","scope":"user","installPath":path,
                "icon":"https://CANARY","description":"<b>CANARY</b>"})
            })
            .collect();
        // One plugin installed for two projects: this folder and another one.
        for project in [dir.clone(), dir.join("elsewhere")] {
            installed.push(json!({"id":"team@a","version":"1","scope":"project",
                "projectPath":project}));
        }
        if args == ["list", "--json"] {
            println!("{}", json!(installed))
        } else {
            println!("{}", json!({"installed":installed,"available":[]}))
        }
        return;
    }
    if mode == "sections" {
        return sections(args);
    }
    if mode == "search" {
        return search(args);
    }
    match mode.as_str() {
        "timeout" => std::thread::sleep(std::time::Duration::from_secs(30)),
        "utf8" => return std::io::stdout().write_all(&[255]).unwrap(),
        "flood" => return std::io::stderr().write_all(&vec![b'x'; 70000]).unwrap(),
        "overflow" => return std::io::stdout().write_all(&vec![b'x'; 17000000]).unwrap(),
        _ => {}
    }
    let installed = json!([{"id":"item00@a","version":"1","scope":"user",
        "installPath":"CANARY","env":{"TOKEN":"CANARY"}}]);
    if args == ["list", "--json"] {
        println!("{installed}");
        return;
    }
    assert_eq!(args, ["list", "--available", "--json"]);
    let available: Vec<_> = (0..41)
        .map(|i| {
            let name = format!("item{:02}", if i == 1 { 0 } else { i });
            let market = if i == 1 { "b" } else { "a" };
            json!({"name":name,"pluginId":format!("{name}@{market}"),"marketplaceName":market,
        "description":"Example","source":"CANARY"})
        })
        .collect();
    println!("{}", json!({"installed":installed,"available":available}));
}

/// Three marketplaces shaped like Claude Code's: official rows with and without
/// `installCount`, directory rows naming their GitHub repository, and a local
/// marketplace known only from an installed item, and one of Claude Code's own
/// `builtin` plugins.
fn sections(args: Vec<String>) {
    let installed = json!([
        {"id":"mine@my-themes","version":"1","scope":"user"},
        {"id":"cc-plugin-review@builtin","version":"1","scope":"user"},
        {"id":"beta@claude-plugins-official","version":"1","scope":"user"}
    ]);
    if args == ["list", "--json"] {
        return println!("{installed}");
    }
    let official = [("alpha", Some(5)), ("beta", Some(900)), ("gamma", None)];
    let mut available: Vec<_> = official
        .into_iter()
        .map(|(name, count)| {
            let mut row = json!({"name":name,"pluginId":format!("{name}@claude-plugins-official"),
                "marketplaceName":"claude-plugins-official","description":"Official",
                "source":"./plugins"});
            if let Some(count) = count {
                row["installCount"] = json!(count);
            }
            row
        })
        .collect();
    let market = "anthropic-plugin-directory";
    available.push(
        json!({"name":"palette","pluginId":format!("palette@{market}"),
        "marketplaceName":market,"description":"Directory",
        "source":{"source":"url","url":"https://github.com/asia-dev-team/palette.git"}}),
    );
    available.push(json!({"name":"loose","pluginId":format!("loose@{market}"),
        "marketplaceName":market,"description":"Directory",
        "source":{"source":"url","url":"https://example.com/loose.git"}}));
    println!("{}", json!({"installed":installed,"available":available}));
}

/// Names that match a search exactly, by prefix, inside the name and only in the
/// description, listed so name order differs from relevance, and a directory
/// `github` with more installs than the official one.
fn search(args: Vec<String>) {
    if args == ["list", "--json"] {
        return println!("[]");
    }
    let official = "claude-plugins-official";
    let rows = [
        ("aardvark", "Works with GitHub issues", 10, official),
        ("agent-github", "Agents", 20, official),
        (
            "github",
            "Directory GitHub server",
            50,
            "anthropic-plugin-directory",
        ),
        ("github", "Official GitHub server", 5, official),
        ("github-tools", "Tools", 1, official),
        ("unrelated", "Nothing", 99, official),
    ];
    let available: Vec<_> = rows
        .into_iter()
        .map(|(name, description, count, market)| {
            json!({"name":name,"pluginId":format!("{name}@{market}"),
                "marketplaceName":market,"description":description,
                "source":"./plugins","installCount":count})
        })
        .collect();
    println!("{}", json!({"installed":[],"available":available}));
}

/// What Shadows asks Codex for an installed read: no remote catalog.
const CODEX_INSTALLED: [&str; 4] = ["list", "--json", "--disable", "remote_plugin"];

fn codex(home: std::path::PathBuf) {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let mode = std::fs::read_to_string(home.join("scenario")).unwrap();
    if mode.starts_with("change-") {
        return change(home, mode, args, true);
    }
    // Installed packages under the profile's cache, so their components are read.
    if mode == "inventory" && args == CODEX_INSTALLED {
        let installed: Vec<_> = ["kit", "ambient"]
            .into_iter()
            .map(|name| {
                let path = home.join("plugins/cache/personal").join(name).join("1");
                json!({"pluginId":format!("{name}@personal"),"name":name,
                "marketplaceName":"personal","version":"1","installed":true,"enabled":true,
                "source":{"source":"local","path":path},"installPolicy":"AVAILABLE",
                "authPolicy":"ON_INSTALL"})
            })
            .collect();
        return println!("{}", json!({"installed":installed,"available":[]}));
    }
    if mode == "timeout" {
        return std::thread::sleep(std::time::Duration::from_secs(30));
    }
    let item = json!({"pluginId":"layout@personal","name":"layout",
        "marketplaceName":"personal","version":null,"installed":true,"enabled":true,
        "source":{"source":"local","path":"CANARY"},"installPolicy":"AVAILABLE",
        "authPolicy":"ON_INSTALL"});
    if args == CODEX_INSTALLED {
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(home.join("installed"))
            .unwrap();
        log.write_all(b"1").unwrap();
        println!("{}", json!({"installed":[item],"available":[]}));
        return;
    }
    assert_eq!(args, ["list", "--available", "--json"]);
    match mode.as_str() {
        "stall" => {
            std::thread::sleep(std::time::Duration::from_secs(25));
            std::fs::write(home.join("finished"), "1").unwrap();
        }
        "logout" => {
            eprintln!("login required");
            std::process::exit(1)
        }
        "unknown" => return println!("[]"),
        "invalid" => return println!("invalid"),
        _ => {}
    }
    println!("{}", json!({"installed":[item],"available":[]}));
}

fn change(dir: std::path::PathBuf, mode: String, args: Vec<String>, codex: bool) {
    if codex && args.len() == 2 && args[1] == "--help" {
        println!(
            "Usage: codex plugin {} <PLUGIN[@MARKETPLACE]> --json",
            args[0]
        );
        return;
    }
    let present = dir.join("present");
    let path = dir.join("plugins/cache/personal/layout/1");
    let selector = "layout@personal";
    let installed = present.exists();
    let item = json!({"pluginId":selector,"name":"layout","marketplaceName":"personal",
        "source":{"source":"local","path":path},"version":"1","installed":installed,
        "enabled":installed,"installPolicy":"AVAILABLE","authPolicy":"ON_INSTALL"});
    let mut rows = vec![];
    if installed {
        rows.push(if codex {
            item.clone()
        } else {
            json!({"id":selector,"version":"1","scope":"user","installPath":path})
        });
    }
    if args[0] == "list" {
        if !codex && args == ["list", "--json"] {
            println!("{}", json!(rows));
        } else {
            let listed = args == ["list", "--json"] || args == CODEX_INSTALLED;
            let available = if installed || listed {
                vec![]
            } else {
                vec![item]
            };
            println!("{}", json!({"installed":rows,"available":available}));
        }
        return;
    }
    let install = !installed;
    let expected = match (codex, install) {
        (true, true) => vec!["add", selector, "--json"],
        (true, false) => vec!["remove", selector, "--json"],
        (false, true) => vec!["install", selector, "--scope", "user", "--json"],
        (false, false) => vec![
            "uninstall",
            selector,
            "--scope",
            "user",
            "--keep-data",
            "--json",
        ],
    };
    assert_eq!(args, expected);
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("writes"))
        .unwrap();
    log.write_all(if install { b"I" } else { b"R" }).unwrap();
    if mode == "change-delay" {
        std::thread::sleep(std::time::Duration::from_secs(2))
    }
    if install {
        std::fs::write(present, "1").unwrap();
        if codex || mode == "change-pair" {
            let meta = path.join(if codex {
                ".codex-plugin"
            } else {
                ".claude-plugin"
            });
            std::fs::create_dir_all(&meta).unwrap();
            std::fs::write(meta.join("plugin.json"), r#"{"name":"layout"}"#).unwrap();
            std::fs::create_dir_all(path.join("skills/layout")).unwrap();
            if mode == "change-pair" {
                std::fs::create_dir_all(path.join("skills/sibling")).unwrap();
                std::fs::write(
                    path.join("skills/sibling/SKILL.md"),
                    "---\nname: sibling\n---\nUnselected",
                )
                .unwrap();
            }
            std::fs::write(
                path.join("skills/layout/SKILL.md"),
                "---\nname: layout\n---\nFixture skill",
            )
            .unwrap();
        }
    } else {
        std::fs::remove_file(present).unwrap()
    }
    if codex && mode == "change-malformed" {
        println!("{}", json!({"pluginId":"different@personal"}));
    } else if codex && mode != "change-lost" {
        println!(
            "{}",
            json!({
                "pluginId":selector,"name":"layout","marketplaceName":"personal","version":"1"
            }),
        );
    } else if mode != "change-lost" {
        println!("{}", json!({"success":true}))
    }
}
