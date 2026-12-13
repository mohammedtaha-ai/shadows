use serde_json::json;
use std::io::Write;

pub(super) fn respond() {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let dir = std::path::PathBuf::from(std::env::var_os("CLAUDE_CONFIG_DIR").unwrap());
    let mode = std::fs::read_to_string(dir.join("scenario")).unwrap();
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
