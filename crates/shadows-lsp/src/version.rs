//! One job: the major version a language server's program says it is.
use std::path::Path;
use std::time::Duration;

use shadows_process::ProcessSpec;

/// A program that starts slowly the first time still answers within this.
const WAIT: Duration = Duration::from_secs(20);

/// The first number `<executable> --version` prints; `None` when it says none.
pub async fn major_version(executable: &Path) -> Option<u64> {
    let mut handle = shadows_process::spawn(ProcessSpec {
        executable: executable.to_path_buf(),
        args: vec!["--version".into()],
        cwd: std::env::temp_dir(),
        env: std::env::vars().collect(),
        capture_stdout: true,
        pipe_stdin: false,
    })
    .ok()?;
    let mut lines = handle.take_stdout_lines()?;
    let read = async {
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(major) = first_number(&line) {
                return Some(major);
            }
        }
        None
    };
    let major = tokio::time::timeout(WAIT, read).await.ok().flatten();
    handle.end_tree(Duration::from_secs(1)).await;
    major
}

fn first_number(line: &str) -> Option<u64> {
    let digits = line.trim_start_matches(|c: char| !c.is_ascii_digit());
    let end = digits.find(|c: char| !c.is_ascii_digit());
    digits[..end.unwrap_or(digits.len())].parse().ok()
}
