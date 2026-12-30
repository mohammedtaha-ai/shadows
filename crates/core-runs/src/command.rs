//! One job: running one program to its end — `git` or `gh`, with arguments and never a shell,
//! within a time limit.
use std::path::Path;
use std::time::Duration;

use shadows_process::{ProcessSpec, spawn};
use tokio::io::AsyncReadExt;

/// The most of a program's output that is kept.
pub(crate) const OUTPUT_MAX: u64 = 64 * 1024 * 1024;

/// Runs `program args` in `cwd` with exactly `env`: its stdout, or its stderr as the error.
/// It reads the end of its input, so one that asks the person something fails at once.
pub(crate) async fn run(
    program: &str,
    args: Vec<String>,
    cwd: &Path,
    env: Vec<(String, String)>,
    limit: Duration,
) -> Result<Vec<u8>, String> {
    let mut handle = spawn(ProcessSpec {
        executable: program.into(),
        args,
        cwd: cwd.to_path_buf(),
        env,
        capture_stdout: true,
        pipe_stdin: true,
    })
    .map_err(|error| format!("{program} could not start: {error}"))?;
    let (stdin, stdout, stderr) = handle
        .take_stdio()
        .ok_or_else(|| format!("{program}'s output could not be read"))?;
    drop(stdin);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let (mut stdout, mut stderr) = (stdout.take(OUTPUT_MAX), stderr.take(OUTPUT_MAX));
    let ended = tokio::time::timeout(limit, async {
        let (read_out, read_err) =
            tokio::join!(stdout.read_to_end(&mut out), stderr.read_to_end(&mut err));
        read_out.and(read_err)?;
        handle.wait().await
    })
    .await;
    let status = match ended {
        Ok(status) => status.map_err(|error| error.to_string())?,
        Err(_) => {
            let _ = handle.terminate_tree();
            return Err(format!("no answer in {} seconds", limit.as_secs()));
        }
    };
    if status.success() {
        return Ok(out);
    }
    let told = if err.trim_ascii().is_empty() {
        &out
    } else {
        &err
    };
    Err(String::from_utf8_lossy(told).trim().to_string())
}
