//! One job: the modes Shadows allows per harness — a decision of
//! Shadows, not a list of what the harness offers.
//!
//! What a harness offers comes from its session (`choices.rs`); this file only
//! says which of those offered modes Shadows lets a turn use at all, how each
//! is named and described, which one is unattended, and which harnesses
//! exist. A mode reaches a menu only if it is here, the harness
//! lists it, and the project allows it.

use std::collections::BTreeMap;

/// Claude Code, run through the pinned ACP adapter.
pub const CLAUDE_CODE: &str = "claude-code";
/// Codex Planner, run through native app-server when explicitly configured.
pub const CODEX: &str = "codex";
/// Codex reads only: sandbox read-only, nothing asked.
pub const CODEX_READ_ONLY: &str = "read-only";
/// Approve for me, Codex's own mode: Codex writes inside the project and its
/// reviewer (approvalsReviewer auto_review) allows or denies each request
/// after a risk review, so none waits for the person. The id stays `ask`, the
/// one stored in projects and threads made before the mode was renamed.
pub const CODEX_ASK: &str = "ask";

/// AYLUL's brain: Claude Code on its own profile, opened without Planner setup.
pub const AYLUL: &str = "aylul";

/// The harnesses that can execute plan tasks, when configured.
pub const EXECUTOR_HARNESSES: [&str; 2] = [CLAUDE_CODE, CODEX];

/// The mode an executor session of harness `kind` runs in, unattended: Claude
/// Code's `auto`, and Codex's Approve for me, whose own reviewer answers its
/// approvals. The check on its reported commit is its one write boundary. None
/// for a harness that cannot execute. It is no project's choice: an executor
/// thread runs in it and in no other mode, whatever its project allows its planning threads.
pub fn executor_mode(kind: &str) -> Option<&'static str> {
    match kind {
        CLAUDE_CODE => Some("auto"),
        CODEX => Some(CODEX_ASK),
        _ => None,
    }
}

/// The mode a reader's session of harness `kind` runs in, unattended: its tools only look.
/// Codex's sandbox holds it to that; Claude Code is given no other tool.
pub fn reader_mode(kind: &str) -> Option<&'static str> {
    match kind {
        CODEX => Some(CODEX_READ_ONLY),
        kind => executor_mode(kind),
    }
}

/// Every harness Shadows knows, in the order a client lists them.
pub const KNOWN: [&str; 3] = [CLAUDE_CODE, CODEX, AYLUL];

/// An allowed mode with the words a client shows for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
}

// Claude Code's own acceptEdits runs file commands inside the project folder
// without a permission request, so Shadows never sees them; anything else is
// asked, and the request waits for the person's answer.
const CLAUDE_CODE_MODES: [Mode; 2] = [
    Mode {
        id: "acceptEdits",
        label: "Accept edits",
        description: "Claude Code edits, creates and deletes files in the project folder \
                      without asking. Other commands ask you first.",
    },
    Mode {
        id: "auto",
        label: "Auto",
        description: "Claude Code decides on its own; nothing is asked.",
    },
];

/// An AYLUL agent has the same modes, on either engine: it works from its own folder, never in
/// a project's.
const AYLUL_MODES: [Mode; 2] = [
    Mode {
        id: "acceptEdits",
        label: "Ask first",
        description: "What changes anything outside the agent's own folder asks you first.",
    },
    Mode {
        id: "auto",
        label: "Auto",
        description: "The agent decides on its own.",
    },
];

// The ids are read out of the table above, so a mode is named once.
const CLAUDE_CODE_MODE_IDS: [&str; CLAUDE_CODE_MODES.len()] = ids(&CLAUDE_CODE_MODES);
const CODEX_MODES: [Mode; 2] = [
    Mode {
        id: CODEX_ASK,
        label: "Approve for me",
        description: "Codex's shell writes inside the project folder. Codex reviews \
                      anything more itself, allowing low-risk requests and refusing \
                      risky ones.",
    },
    Mode {
        id: CODEX_READ_ONLY,
        label: "Read only",
        description: "Codex reads files and uses Shadows planning tools. \
                      Filesystem writes are refused and nothing is asked.",
    },
];
const CODEX_MODE_IDS: [&str; CODEX_MODES.len()] = ids(&CODEX_MODES);

const fn ids<const N: usize>(modes: &[Mode; N]) -> [&'static str; N] {
    let mut out = [""; N];
    let mut i = 0;
    while i < N {
        out[i] = modes[i].id;
        i += 1;
    }
    out
}

/// The allowed modes of `kind` with their labels and descriptions, in the
/// order a client lists them.
pub fn modes(kind: &str) -> &'static [Mode] {
    match kind {
        CLAUDE_CODE => &CLAUDE_CODE_MODES,
        AYLUL => &AYLUL_MODES,
        CODEX => &CODEX_MODES,
        _ => &[],
    }
}

/// The ids of `modes(kind)`, in the same order. Empty for a harness whose
/// modes Shadows does not know.
pub fn allowed_modes(kind: &str) -> &'static [&'static str] {
    match kind {
        CLAUDE_CODE | AYLUL => &CLAUDE_CODE_MODE_IDS,
        CODEX => &CODEX_MODE_IDS,
        _ => &[],
    }
}

/// The allowed mode that asks nothing: the one that would let a refused
/// permission through.
pub fn unattended_mode(kind: &str) -> Option<&'static str> {
    match kind {
        CLAUDE_CODE | AYLUL => Some("auto"),
        _ => None,
    }
}

/// The mode a new conversation on `kind` starts in, also used when its
/// remembered mode is disallowed. A Planner on Claude Code starts in `auto`, so
/// Claude Code decides its own shell commands; AYLUL stays in `acceptEdits`.
pub fn default_mode(kind: &str) -> Option<&'static str> {
    match kind {
        CLAUDE_CODE => Some("auto"),
        AYLUL => Some("acceptEdits"),
        CODEX => Some(CODEX_ASK),
        _ => None,
    }
}

pub fn is_known(kind: &str) -> bool {
    KNOWN.contains(&kind)
}

/// Whether a turn can run on `kind` in this daemon. Claude Code's three paths
/// are required flags, so a running daemon always has them.
pub fn is_available(kind: &str) -> bool {
    kind == CLAUDE_CODE
}

/// `is_available`, plus AYLUL when the daemon has an `aylul` profile.
pub fn is_available_with(kind: &str, aylul_configured: bool) -> bool {
    is_available(kind) || (kind == AYLUL && aylul_configured)
}

/// What a new project allows: every mode of every harness's policy.
pub fn default_modes() -> BTreeMap<String, Vec<String>> {
    KNOWN
        .iter()
        .filter(|kind| !allowed_modes(kind).is_empty())
        .map(|kind| {
            let modes = allowed_modes(kind).iter().map(|m| m.to_string()).collect();
            (kind.to_string(), modes)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_initial_and_unattended_modes_are_allowed() {
        for kind in KNOWN {
            let ids: Vec<&str> = modes(kind).iter().map(|m| m.id).collect();
            assert_eq!(ids, allowed_modes(kind), "{kind}");
            let wanted = [default_mode(kind), unattended_mode(kind)];
            for id in wanted.into_iter().flatten() {
                assert!(ids.contains(&id), "{kind} {id}");
            }
        }
        assert_eq!(unattended_mode(AYLUL), Some("auto"));
        assert_eq!(default_mode(CLAUDE_CODE), Some("auto"));
        assert_eq!(allowed_modes(CODEX), [CODEX_ASK, CODEX_READ_ONLY]);
        assert_eq!(default_mode(CODEX), Some(CODEX_ASK));
        assert_eq!(unattended_mode(CODEX), None);
    }
}
