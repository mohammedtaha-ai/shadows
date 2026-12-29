use super::{
    config::{read_json, write_json, Failure, LaunchConfig},
    ReadyConnection,
};
use serde::{Deserialize, Serialize};
use shadows_process::{spawn_persistent_logged, ProcessIdentity, ProcessSpec};
use std::{
    fs,
    io::{Read, Seek, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Deserialize)]
pub struct Receipt {
    pub runtime_id: String,
    pub configuration_id: String,
    pub origin: String,
    pub database: PathBuf,
    pub process: ProcessIdentity,
    #[serde(default)]
    pub desktop_token: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Pending {
    configuration_id: String,
    process: ProcessIdentity,
}
pub fn record_path(root: &Path, id: &str) -> PathBuf {
    root.join("runtimes").join(format!("{id}.json"))
}
pub fn pending_path(root: &Path, id: &str) -> PathBuf {
    record_path(root, id).with_extension("pending.json")
}
/// What Core said on stderr since its last start.
pub fn log_path(root: &Path, id: &str) -> PathBuf {
    record_path(root, id).with_extension("log")
}
#[cfg(test)]
pub fn read_receipt(path: &Path) -> Result<Receipt, Failure> {
    read_json(path)?.ok_or("core_unavailable")
}
fn remaining(deadline: Instant) -> Result<Duration, Failure> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        Err("core_start_timeout")
    } else {
        Ok(left)
    }
}
fn client(timeout: Duration) -> Result<reqwest::blocking::Client, Failure> {
    reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(timeout)
        .build()
        .map_err(|_| "core_unavailable")
}
fn verify(
    config: &LaunchConfig,
    receipt: &Receipt,
    deadline: Instant,
) -> Result<ReadyConnection, Failure> {
    if receipt.configuration_id != config.configuration_id
        || receipt.origin != config.origin
        || fs::canonicalize(&receipt.database).ok().as_ref() != Some(&config.db)
        || fs::canonicalize(&receipt.process.executable).ok().as_ref() != Some(&config.executable)
        || !receipt.process.is_current().unwrap_or(false)
    {
        return Err("core_identity_mismatch");
    }
    let timeout = remaining(deadline)?.min(Duration::from_secs(1));
    let response = client(timeout)?
        .get(format!("{}/api/runtime", config.origin))
        .send()
        .map_err(|_| "core_unavailable")?;
    if response.status() != 200 {
        return Err("core_identity_mismatch");
    }
    let mut bytes = Vec::new();
    response
        .take(4097)
        .read_to_end(&mut bytes)
        .map_err(|_| "core_unavailable")?;
    if bytes.len() > 4096 {
        return Err("core_identity_mismatch");
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Identity {
        runtime_id: String,
        configuration_id: String,
    }
    let identity: Identity =
        serde_json::from_slice(&bytes).map_err(|_| "core_identity_mismatch")?;
    if identity.runtime_id != receipt.runtime_id
        || identity.configuration_id != config.configuration_id
        || uuid::Uuid::parse_str(&identity.runtime_id).is_err()
    {
        return Err("core_identity_mismatch");
    }
    Ok(ReadyConnection {
        origin: config.origin.clone(),
        configuration_id: config.configuration_id.clone(),
        runtime_id: identity.runtime_id,
        desktop_token: receipt.desktop_token.clone(),
    })
}
/// What Core keeps of this program's environment: its own system's, and how the person's
/// network is reached. A key of theirs is not among them.
const INHERITED: [&str; 40] = [
    "SystemRoot",
    "SystemDrive",
    "ComSpec",
    "PATHEXT",
    "PATH",
    "USERPROFILE",
    "HOME",
    "HOMEDRIVE",
    "HOMEPATH",
    "USERNAME",
    "USER",
    "SHELL",
    "LANG",
    "APPDATA",
    "LOCALAPPDATA",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramData",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "TEMP",
    "TMP",
    "TMPDIR",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "NODE_EXTRA_CA_CERTS",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "XDG_RUNTIME_DIR",
    "XDG_CONFIG_HOME",
    "XDG_CACHE_HOME",
    "XDG_DATA_HOME",
    "SSH_AUTH_SOCK",
    "LC_ALL",
    "TZ",
    "REQUESTS_CA_BUNDLE",
    "CURL_CA_BUNDLE",
    "GIT_SSL_CAINFO",
];

/// `path` with the folders of these programs: an app started from the desktop does not have the
/// shell's own, and Core starts `npx` and `git` by name.
fn with_programs(path: &str, programs: [&Path; 2]) -> String {
    let mut folders: Vec<PathBuf> = std::env::split_paths(path).collect();
    for folder in programs.iter().filter_map(|program| program.parent()) {
        let folder = dunce::simplified(folder).to_path_buf();
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    std::env::join_paths(folders)
        .ok()
        .and_then(|joined| joined.into_string().ok())
        .unwrap_or_else(|| path.to_owned())
}

/// Held while Core is started or stopped, so that neither happens during the other.
fn lock(record: &Path, deadline: Instant) -> Result<fs::File, Failure> {
    fs::create_dir_all(record.parent().unwrap()).map_err(|_| "core_config_unavailable")?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(record.with_extension("startup"))
        .map_err(|_| "core_config_unavailable")?;
    while lock.try_lock().is_err() {
        remaining(deadline)?;
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(lock)
}

/// Whether the program on disk was built after this Core started: Core writes its receipt once,
/// when it is ready.
fn updated_since(record: &Path, executable: &Path) -> bool {
    let modified = |path: &Path| fs::metadata(path).and_then(|file| file.modified());
    match (modified(record), modified(executable)) {
        (Ok(started), Ok(built)) => built > started,
        _ => false,
    }
}

/// Why a start failed, by the last thing Core said.
pub fn start_failure(log: &Path) -> Failure {
    match last_words(log) {
        // SQLx's words for a migration this program does not have.
        Some(words) if words.contains("previously applied but is missing") => "core_database_newer",
        _ => "core_start_failed",
    }
}

/// The last line of `log` that says what went wrong, without its colours.
pub fn last_words(log: &Path) -> Option<String> {
    const TAIL: u64 = 16_384;
    let mut file = fs::File::open(log).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(std::io::SeekFrom::Start(length.saturating_sub(TAIL)))
        .ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut plain = String::with_capacity(text.len());
    let mut rest = text.chars();
    while let Some(next) = rest.next() {
        if next == '\u{1b}' {
            // A colour: `ESC [ … m`.
            rest.by_ref().find(char::is_ascii_alphabetic);
        } else {
            plain.push(next);
        }
    }
    let said = plain.split("\nStack backtrace:").next()?;
    let mut lines = said.lines().map(str::trim);
    // A refused argument is explained first and followed by how to ask for help.
    let refused = lines.clone().find(|line| line.starts_with("error: "));
    let line = refused.or_else(|| {
        lines.rfind(|line| {
            !line.is_empty() && !line.starts_with("note: ") && !line.contains(" INFO ")
        })
    })?;
    // `anyhow` numbers its causes when there are several.
    let line = line
        .split_once(": ")
        .filter(|(number, _)| number.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(line, |(_, cause)| cause);
    Some(line.chars().take(300).collect())
}

/// How many tasks this Core's agents are building; `None` when it does not say in time.
pub fn tasks_running(origin: &str) -> Option<usize> {
    #[derive(Deserialize)]
    struct Project {
        id: String,
    }
    #[derive(Deserialize)]
    struct Execution {
        state: String,
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    let client = client(Duration::from_secs(1)).ok()?;
    let projects: Vec<Project> = client
        .get(format!("{origin}/api/projects"))
        .send()
        .ok()?
        .json()
        .ok()?;
    let mut running = 0;
    for project in projects {
        remaining(deadline).ok()?;
        let executions: Vec<Execution> = client
            .get(format!("{origin}/api/projects/{}/executions", project.id))
            .send()
            .ok()?
            .json()
            .ok()?;
        running += executions
            .iter()
            .filter(|run| run.state == "running")
            .count();
    }
    Some(running)
}

/// Waits until `process` is gone; `false` when it is still there after `patience`.
fn gone(process: &ProcessIdentity, patience: Duration) -> bool {
    let deadline = Instant::now() + patience;
    while process.is_current().unwrap_or(false) {
        if remaining(deadline).is_err() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// Ends the Core this configuration started, if it runs. It is asked first, so that it stops its
/// agents and writes down where they were. One that cannot be asked, or does not end, is ended by
/// its recorded identity, and says at its next start that it was cut.
pub fn stop_running(config: &LaunchConfig, root: &Path) -> Result<(), Failure> {
    // Core allows its agents ten seconds and its open requests ten more.
    const PATIENCE: Duration = Duration::from_secs(25);
    let record = record_path(root, &config.configuration_id);
    let _lock = lock(&record, Instant::now() + Duration::from_secs(35))?;
    let current = |process: &ProcessIdentity| process.is_current().unwrap_or(false);
    let receipt = read_json::<Receipt>(&record)
        .ok()
        .flatten()
        .filter(|receipt| current(&receipt.process));
    let process = match &receipt {
        Some(receipt) => receipt.process.clone(),
        None => match read_json::<Pending>(&pending_path(root, &config.configuration_id)) {
            Ok(Some(pending)) if current(&pending.process) => pending.process,
            _ => return Ok(()),
        },
    };
    if let Some(token) = receipt.and_then(|receipt| receipt.desktop_token) {
        let asked = client(Duration::from_secs(5))?
            .post(format!("{}/api/desktop/stop", config.origin))
            .bearer_auth(token)
            .send();
        if asked.is_ok_and(|answer| answer.status().is_success()) && gone(&process, PATIENCE) {
            return Ok(());
        }
    }
    for force in [false, true] {
        let _ = process.end(force);
        if gone(
            &process,
            if force {
                Duration::from_secs(5)
            } else {
                PATIENCE
            },
        ) {
            return Ok(());
        }
    }
    Err("core_stop_failed")
}

pub fn ensure_running(
    config: &LaunchConfig,
    root: &Path,
    timeout: Duration,
) -> Result<ReadyConnection, Failure> {
    let deadline = Instant::now() + timeout;
    let record = record_path(root, &config.configuration_id);
    let log = log_path(root, &config.configuration_id);
    let _lock = lock(&record, deadline)?;
    if let Some(receipt) = read_json::<Receipt>(&record)? {
        if receipt.process.is_current().unwrap_or(false) {
            let ready = verify(config, &receipt, deadline)?;
            return if updated_since(&record, &config.executable) {
                Err("core_updated")
            } else {
                Ok(ready)
            };
        }
    }
    let pending_file = pending_path(root, &config.configuration_id);
    let mut pending = read_json::<Pending>(&pending_file)?.filter(|pending| {
        pending.configuration_id == config.configuration_id
            && pending.process.is_current().unwrap_or(false)
    });
    if pending.is_none() {
        let socket = config.socket()?;
        if TcpStream::connect_timeout(
            &socket,
            remaining(deadline)?.min(Duration::from_millis(250)),
        )
        .is_ok()
        {
            return Err("core_address_in_use");
        }
        // SQLite interprets the verbatim Windows prefix as URL query syntax.
        // Simplify only safe canonical paths at the CLI boundary.
        let text = |path: &Path| dunce::simplified(path).to_string_lossy().into_owned();
        let mut args = vec![
            "serve".into(),
            "--db".into(),
            text(&config.db),
            "--bind".into(),
            socket.to_string(),
            "--node".into(),
            text(&config.node),
            "--adapter".into(),
            text(&config.adapter),
            "--harness".into(),
            text(&config.harness),
            "--aylul-config".into(),
            text(&config.aylul_config),
            "--desktop-record".into(),
            text(&record),
            "--desktop-configuration".into(),
            config.configuration_id.clone(),
        ];
        if let Some((codex, home)) = config.codex.as_ref().zip(config.codex_home.as_ref()) {
            args.extend([
                "--codex".into(),
                text(codex),
                "--codex-home".into(),
                text(home),
            ]);
        }
        let mut env: Vec<(String, String)> = std::env::vars()
            .filter(|(name, _)| INHERITED.iter().any(|kept| kept.eq_ignore_ascii_case(name)))
            .collect();
        if let Some((_, path)) = env
            .iter_mut()
            .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
        {
            *path = with_programs(path, [&config.node, &config.harness]);
        }
        // Core runs for days and its log is emptied only at a start: a line for each request
        // would fill the disk.
        env.push((
            "RUST_LOG".into(),
            "shadows=info,shadows_http=warn,warn".into(),
        ));
        let mut words = fs::File::create(&log).map_err(|_| "core_config_unavailable")?;
        let process = spawn_persistent_logged(
            ProcessSpec {
                executable: config.executable.clone(),
                args,
                cwd: root.to_path_buf(),
                env,
                capture_stdout: false,
                pipe_stdin: false,
            },
            words.try_clone().map_err(|_| "core_config_unavailable")?,
        )
        .map_err(|error| {
            let _ = writeln!(words, "{error}");
            start_failure(&log)
        })?;
        let launched = Pending {
            configuration_id: config.configuration_id.clone(),
            process,
        };
        write_json(&pending_file, &launched)?;
        pending = Some(launched);
    }
    let pending = pending.unwrap();
    loop {
        remaining(deadline)?;
        if let Some(receipt) = read_json::<Receipt>(&record)? {
            if receipt.process == pending.process {
                match verify(config, &receipt, deadline) {
                    Ok(ready) => {
                        let _ = fs::remove_file(&pending_file);
                        return Ok(ready);
                    }
                    Err("core_unavailable") => {}
                    Err(error) => return Err(error),
                }
            } else if receipt.process.is_current().unwrap_or(false) {
                return Err("core_identity_mismatch");
            }
        }
        if !pending.process.is_current().unwrap_or(false) {
            return Err(start_failure(&log));
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}
