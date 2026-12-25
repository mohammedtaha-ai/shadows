//! One job: the files an attempt's own tool calls wrote outside the place it was given: the folder
//! it works in, or in the person's folder the paths their permission names.
//!
//! Nothing here prevents such a write, so it is told: on the attempt, to whoever judges it, to its
//! agent when it is sent back, and to the policy that would let the work in by itself. One in the
//! person's folder beside the permission also stops the agent (`stop_at_end`). Shadows
//! puts nothing back: what stands there now may be the person's. A command names no file, so what
//! one wrote outside is not known. A file in the system's temporary folder is an agent's scratch
//! and is left out, unless the project itself lies there.
use crate::{Attempt, AttemptId, Runs, RunsError};
use codebase::Codebase;
use std::path::{Path, PathBuf};

/// How many paths a prompt names before it counts the rest.
const NAMED: usize = 20;

impl Runs {
    /// Keeps on the attempt what its calls wrote outside its folder so far. A read that fails is
    /// logged, and the next look makes it good.
    pub(crate) async fn note_outside(&self, id: &AttemptId) {
        if let Err(error) = self.look_outside(id).await {
            tracing::warn!(attempt = %id, %error, "runs.outside_unread");
        }
    }

    pub(crate) async fn look_outside(&self, id: &AttemptId) -> Result<Vec<String>, RunsError> {
        let attempt = self.inner.store.get(id).await?;
        let own = self.own_top(&attempt).await?;
        let project = self.folder(&attempt.project_id).await.ok();
        let scratch = std::env::temp_dir();
        let within = |dir: &Path, path: &str| Codebase::named_inside(dir, path).is_some();
        let permission = match self.grant_of(&attempt).await {
            Err(RunsError::PermissionEnded) => None,
            read => read?,
        };
        // What was found under a permission stands once it is over.
        let mut outside = attempt.wrote_outside.clone();
        for card in self.cards_of(&attempt).await? {
            let beside = |path: &String| permission.as_ref().is_some_and(|one| !one.admits(path));
            let beside = card.wrote.into_iter().filter(beside);
            let beside = beside.map(|path| own.join(path).to_string_lossy().replace('\\', "/"));
            let beyond = card.wrote_outside.into_iter().filter(|path| {
                let of_project = (project.as_deref()).is_some_and(|dir| within(dir, path));
                !within(&own, path) && (of_project || !within(&scratch, path))
            });
            for path in beside.chain(beyond) {
                if !outside.contains(&path) {
                    outside.push(path);
                }
            }
        }
        if outside != attempt.wrote_outside {
            self.inner.store.keep_outside(id, &outside).await?;
        }
        Ok(outside)
    }

    /// The top of what the attempt may call its own: the whole folder made for its work, or the
    /// project's folder.
    async fn own_top(&self, attempt: &Attempt) -> Result<PathBuf, RunsError> {
        let folder = self.ran_in(attempt).await?;
        let Some(id) = &attempt.workspace_id else {
            return Ok(folder);
        };
        let prefix = self.inner.workspaces.get(id).await?.prefix;
        let depth = prefix.split('/').filter(|part| !part.is_empty()).count();
        Ok(folder
            .ancestors()
            .nth(depth)
            .map_or_else(|| folder.clone(), Path::to_path_buf))
    }

    /// For whoever judges `attempt`; none when it wrote nowhere else.
    pub(crate) fn outside_told(attempt: &Attempt) -> Option<String> {
        Some(format!(
            "It also wrote outside the place it was given, which no commit of it shows: {}. \
             Shadows put nothing back.",
            Self::outside_named(attempt)?
        ))
    }

    /// For the agent of `attempt` itself.
    pub(crate) fn outside_asked(attempt: &Attempt) -> Option<String> {
        Some(format!(
            "You also wrote outside the place you were given: {}. Do not write there again, even to \
             undo a change. Describe the change in your report and leave recovery to the person.",
            Self::outside_named(attempt)?
        ))
    }

    fn outside_named(attempt: &Attempt) -> Option<String> {
        let paths = &attempt.wrote_outside;
        let named = paths.iter().take(NAMED).cloned().collect::<Vec<_>>();
        match paths.len().saturating_sub(NAMED) {
            _ if paths.is_empty() => None,
            0 => Some(named.join(", ")),
            more => Some(format!("{} and {more} more", named.join(", "))),
        }
    }
}
