use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

/// `shadows serve` must print exactly one local address and must not open a
/// browser. The daemon stops at printing.
#[test]
fn serve_prints_one_local_address_and_does_not_open_a_browser() {
    let exe = env!("CARGO_BIN_EXE_shadows");
    let tmp = tempfile::tempdir().unwrap();
    let harness = tmp.path().join("claude.exe");
    let adapter = tmp.path().join("adapter.js");
    std::fs::write(&harness, "").unwrap();
    std::fs::write(&adapter, "").unwrap();
    let mut child = Command::new(exe)
        .arg("serve")
        .arg("--db")
        .arg(tmp.path().join("shadows.sqlite3"))
        .arg("--bind")
        .arg("127.0.0.1:0")
        // Required, with no default: the harness is resolved from
        // explicit configuration and refuses a bare name, which would be a PATH
        // lookup. The version probe may fail; startup records it as unknown.
        .arg("--harness")
        .arg(harness)
        .arg("--node")
        .arg(shadows_core::testing::tree_probe_path())
        .arg("--adapter")
        .arg(adapter)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("daemon should start");

    let stdout = child.stdout.take().unwrap();
    let mut lines = BufReader::new(stdout).lines();
    // What it found on this machine, such as Codex, is printed before.
    let addr = (lines.by_ref().map_while(Result::ok))
        .find_map(|line| {
            line.strip_prefix("shadows serve listening on http://")
                .map(str::to_string)
        })
        .expect("the daemon says where it listens");
    assert!(addr.starts_with("127.0.0.1:"), "{addr}");

    // What it serves is an API, not a page, and with no
    // `--allow-origin` it admits Vite's dev server under both of its names.
    let projects = request(&addr, "GET /api/projects HTTP/1.1\r\n");
    let preflights: Vec<String> = shadows::config::DEFAULT_ALLOWED_ORIGINS
        .iter()
        .map(|origin| {
            request(
                &addr,
                &format!(
                    "OPTIONS /api/projects HTTP/1.1\r\nOrigin: {origin}\r\n\
                     Access-Control-Request-Method: POST\r\n"
                ),
            )
        })
        .collect();

    child.kill().unwrap();
    child.wait().unwrap();

    assert!(projects.starts_with("HTTP/1.1 200"), "{projects}");
    for (origin, response) in shadows::config::DEFAULT_ALLOWED_ORIGINS
        .iter()
        .zip(&preflights)
    {
        assert!(
            response
                .to_ascii_lowercase()
                .contains(&format!("access-control-allow-origin: {origin}")),
            "{origin} was not allowed by default:\n{response}"
        );
    }
}

/// One request on its own connection; returns the response's status line and
/// headers.
fn request(addr: &str, head: &str) -> String {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .unwrap();
    write!(stream, "{head}Host: {addr}\r\nConnection: close\r\n\r\n").unwrap();
    let mut response = String::new();
    let mut buf = [0u8; 4096];
    while !response.contains("\r\n\r\n") {
        let n = stream.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        response.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
    response
}

/// Startup asks the harness for its version before it binds. An executable
/// that never answers `--version` must not hold the daemon up: the version is
/// recorded as unknown and the daemon serves. `tree_probe` given `--version`
/// sleeps for ten minutes, which is that executable.
#[test]
fn a_harness_that_never_answers_its_version_does_not_hold_startup() {
    let tmp = tempfile::tempdir().unwrap();
    let adapter = tmp.path().join("adapter.js");
    std::fs::write(&adapter, "").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_shadows"))
        .arg("serve")
        .arg("--db")
        .arg(tmp.path().join("shadows.sqlite3"))
        .arg("--bind")
        .arg("127.0.0.1:0")
        .arg("--harness")
        .arg(shadows_core::testing::tree_probe_path())
        .arg("--node")
        .arg(shadows_core::testing::tree_probe_path())
        .arg("--adapter")
        .arg(adapter)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("daemon should start");

    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let listening = (BufReader::new(stdout).lines().map_while(Result::ok))
            .find(|line| line.starts_with("shadows serve listening on "));
        let _ = tx.send(listening);
    });
    let listening = rx.recv_timeout(std::time::Duration::from_secs(30));
    child.kill().unwrap();
    child.wait().unwrap();

    let listening = listening
        .expect("the daemon never bound: startup waited on `--version`")
        .expect("the daemon says where it listens");
    assert!(listening.contains("http://127.0.0.1:"), "{listening}");
}
