//! What a designer's session is told: its Screens once, then only what changed.
use crate::{Turns, TurnsError, design_targets::Evidence};
use core_db::{CommandContext, StorageError, Tx};
use core_design::{Design, ElementContent};
use core_grants::Grant;
use core_harness::{CarriedContext, ContextSource, Harness};
use core_plans::TaskContent;
use core_threads::{DesignOrigin, PlanningThread, ScreenScope, ThreadId, Threads};
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl Turns {
    /// What `session` has not heard yet, or nothing. A session that lost what it heard
    /// (compaction, expiry) is owed all of it again.
    pub(crate) async fn designer_context(
        &self,
        thread: &ThreadId,
        session: &str,
    ) -> Result<Option<CarriedContext>, TurnsError> {
        let mut tx = self.storage.reader().begin().await?;
        let heard = Harness::heard_sources_in(&mut tx, thread, session).await?;
        let row = Threads::get_in(&mut tx, thread).await?;
        let (mut parts, mut sources) = (Vec::new(), Vec::new());
        let mut news = |kind: &str, id: String, version: i64| {
            let source = ContextSource {
                kind: kind.into(),
                id,
                version,
            };
            let fresh = !heard.contains(&source);
            if fresh {
                sources.push(source);
            }
            fresh
        };
        let selection = news(
            "design_selection",
            thread.to_string(),
            row.scope_revision.unwrap_or_default(),
        );
        if selection {
            let screens = self.screens_brief(&mut tx, &row).await?;
            let workspace = self.design.design_workspace(&row.project_id, thread)?;
            parts.push(format!(
                "Your workspace: {}\nThe Screens this conversation designs: {}",
                workspace.display(),
                if screens.is_empty() {
                    "none yet. Talk about what is needed, and propose Screens with \
                     design_target_suggest"
                        .to_owned()
                } else {
                    json!(screens).to_string()
                }
            ));
        }
        for target in &row.targets {
            let id = &target.screen.id;
            if let Some(now) = Design::element_in(&mut tx, &row.project_id, id, None).await?
                && news("design_screen", id.clone(), now.revision)
                && !selection
            {
                parts.push(format!(
                    "Screen {id} is now revision {}: {}",
                    now.revision,
                    json!(now.content)
                ));
            }
            let (head, approved) = Design::mockup_state_in(&mut tx, &row.project_id, id).await?;
            if let (Some(head), Some(approved)) = (head, approved)
                && news("mockup_approved", head.mockup_id, approved)
                && !selection
            {
                parts.push(format!(
                    "The person approved your design of {id}, v{approved}."
                ));
            }
        }
        for entry in Threads::recent_designer_messages_in(&mut tx, thread).await? {
            if news(
                "design_session_message",
                entry.id.to_string(),
                entry.ordinal,
            ) {
                parts.push(format!(
                    "From the Planner (source_ordinal {}): {}",
                    entry.ordinal, entry.body
                ));
            }
        }
        if parts.is_empty() {
            return Ok(None);
        }
        let text = format!("[Shadows] {}", parts.join("\n\n"));
        Ok(Some(CarriedContext {
            digest: CommandContext::fingerprint("design.brief", &json!(sources)),
            detail_tokens: text.len().div_ceil(4) as i64,
            text,
            sources,
            index_tokens: 0,
            over_tokens: 0,
            cuts: vec![],
        }))
    }

    /// The Screens of a design conversation as they stand now.
    pub async fn mockup_targets_for(&self, grant: &Grant) -> Result<Vec<Value>, TurnsError> {
        let thread = grant
            .thread_id
            .as_ref()
            .ok_or(StorageError::NotFound("designer"))?;
        let mut tx = self.storage.reader().begin().await?;
        core_grants::Grants::check_designer_in(&mut tx, grant, thread)
            .await
            .map_err(|e| TurnsError::InvalidCommand(e.to_string()))?;
        let row = Threads::get_in(&mut tx, thread).await?;
        self.screens_brief(&mut tx, &row).await
    }

    async fn screens_brief(
        &self,
        tx: &mut Tx,
        row: &PlanningThread,
    ) -> Result<Vec<Value>, TurnsError> {
        let project = &row.project_id;
        let ev = Evidence::load(tx, project).await?;
        let linked = row.design_origin == Some(DesignOrigin::Linked);
        let mut screens = Vec::with_capacity(row.targets.len());
        let mut written = BTreeMap::new();
        for ScreenScope { screen, task } in &row.targets {
            let element = Design::element_in(tx, project, &screen.id, Some(screen.revision))
                .await?
                .ok_or(StorageError::NotFound("Screen revision"))?;
            let ElementContent::Screen(content) = element.content else {
                continue;
            };
            let bound = ev.matches(screen, task.as_ref(), linked);
            let tasks = ev.tasks.iter().filter_map(|t| {
                let mut pins = bound.iter().filter(|b| b.binding == t.id).peekable();
                pins.peek()?;
                Some((&t.content, pins.all(|b| b.completed)))
            });
            let tasks = tasks_brief(&screen.id, tasks, &mut written);
            let (head, approved) = Design::mockup_state_in(tx, project, &screen.id).await?;
            let mut brief = json!({"id": screen.id, "revision": screen.revision,
                "content": content,
                "expected_revision": head.as_ref().map_or(0, |head| head.revision)});
            if let Some(approved) = approved {
                brief["approved_mockup"] = approved.into();
            }
            if !tasks.is_empty() {
                brief["tasks"] = tasks.into();
            }
            screens.push(brief);
        }
        Ok(screens)
    }
}

/// What one Screen's brief says of the tasks that build it; the flag says a task is finished.
/// `written` holds each task already told in full, and the Screen it was told under.
fn tasks_brief<'t>(
    screen: &str,
    tasks: impl Iterator<Item = (&'t TaskContent, bool)>,
    written: &mut BTreeMap<String, String>,
) -> Vec<Value> {
    let mut told = Vec::new();
    for (task, done) in tasks {
        let entry = if done {
            json!({"title": task.title, "done": true})
        } else {
            let full =
                json!({"title": task.title, "goal": task.goal, "acceptance": task.acceptance});
            let first = written
                .entry(full.to_string())
                .or_insert_with(|| screen.to_owned());
            if first == screen {
                full
            } else {
                json!({"title": task.title, "same_as": first})
            }
        };
        if !told.contains(&entry) {
            told.push(entry);
        }
    }
    told
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(title: &str) -> TaskContent {
        TaskContent {
            number: 1,
            title: title.into(),
            goal: "A goal".into(),
            reads: vec![],
            writes: vec![],
            acceptance: vec![],
            phases: vec![],
            contract: None,
        }
    }

    #[test]
    fn a_finished_task_of_two_plan_versions_is_one_short_entry() {
        let (first, second) = (task("Sign in"), task("Sign in"));
        let told = tasks_brief(
            "E1",
            [(&first, true), (&second, true)].into_iter(),
            &mut BTreeMap::new(),
        );
        assert_eq!(told, [json!({"title": "Sign in", "done": true})]);
    }

    #[test]
    fn an_unfinished_task_is_told_in_full_under_its_first_screen_only() {
        let task = task("Sign in");
        let mut written = BTreeMap::new();
        let full = json!({"title": "Sign in", "goal": "A goal", "acceptance": []});
        let twice = [(&task, false), (&task, false)];
        assert_eq!(tasks_brief("E1", twice.into_iter(), &mut written), [full]);
        assert_eq!(
            tasks_brief("E2", twice.into_iter(), &mut written),
            [json!({"title": "Sign in", "same_as": "E1"})]
        );
    }
}
