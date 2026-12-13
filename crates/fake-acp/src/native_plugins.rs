use serde_json::json;
use std::io::Write;

pub(super) fn respond() {
    if let Some(home) = std::env::var_os("CODEX_HOME") {
        return codex(std::path::PathBuf::from(home));
    }
    let args: Vec<_> = std::env::args().skip(2).collect();
    let dir = std::path::PathBuf::from(std::env::var_os("CLAUDE_CONFIG_DIR").unwrap());
    let mode = std::fs::read_to_string(dir.join("scenario")).unwrap();
    if mode == "inventory" {
        let installed: Vec<_> = ["kit@a", "kit@b", "missing@a"]
            .into_iter()
            .map(|id| {
                let (name, market) = id.split_once('@').unwrap();
                let path = dir.join("plugins/cache").join(market).join(name).join("1");
                json!({"id":id,"version":"1","scope":"user","installPath":path,
                "icon":"https://CANARY","description":"<b>CANARY</b>"})
            })
            .collect();
        if args == ["list", "--json"] {
            println!("{}", json!(installed))
        } else {
            println!("{}", json!({"installed":installed,"available":[]}))
        }
        return;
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

fn codex(home: std::path::PathBuf) {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let mode = std::fs::read_to_string(home.join("scenario")).unwrap();
    let item = json!({"pluginId":"layout@personal","name":"layout",
        "marketplaceName":"personal","version":null,"installed":true,"enabled":true,
        "source":{"source":"local","path":"CANARY"},"installPolicy":"AVAILABLE",
        "authPolicy":"ON_INSTALL"});
    if args == ["list", "--json"] {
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
