//! Eligibility joins task contracts with delivery evidence within one database snapshot.
use crate::{Turns, TurnsError};
use code_record::CodeRecord;
use core_db::{StorageError, Tx};
use core_design::{Design, ElementContent, Stage};
use core_plans::{ElementAction, Plans};
use core_projects::ProjectId;
use core_threads::{
    DesignOfferId, DesignOrigin, DesignScreenRef, DesignTaskRef, OfferedScreen, ScreenScope,
    Threads,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaskEvidence {
    #[serde(rename = "ref")]
    pub binding: DesignTaskRef,
    pub workflow_revision: i64,
    pub state: String,
    pub title: String,
    pub action: ElementAction,
    pub file: String,
    pub symbol_id: Option<String>,
    pub completed: bool,
}
#[derive(Clone, Serialize, ToSchema)]
pub struct DesignTarget {
    pub screen: DesignScreenRef,
    pub name: String,
    pub route: Option<String>,
    pub built_revision: Option<i64>,
    pub behind: bool,
    pub build_state: code_record::BuildState,
    pub confirmed: Option<code_record::Confirmation>,
    pub why: Option<String>,
    pub implemented_files: Vec<code_record::ElementTask>,
    pub eligible: bool,
    pub reason: Option<String>,
    pub tasks: Vec<TaskEvidence>,
}
#[derive(Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in=Query)]
pub struct TargetFilter {
    pub workflow_id: Option<String>,
    pub version: Option<i64>,
    pub task: Option<u32>,
    pub screen_id: Option<String>,
    pub after: Option<String>,
    pub limit: Option<usize>,
}
#[derive(Serialize, ToSchema)]
pub struct DesignPage {
    pub items: Vec<DesignTarget>,
    pub next: Option<String>,
}
#[derive(Serialize, ToSchema)]
pub struct RoleChoice {
    pub kind: String,
    pub entry_mode: DesignOrigin,
    pub available: bool,
    pub reason: Option<String>,
    pub recovery: Option<String>,
}
#[derive(Serialize, ToSchema)]
pub struct ProjectRole {
    pub id: String,
    pub label: String,
    pub icon_key: String,
    pub tone: String,
    pub entry_modes: Vec<DesignOrigin>,
    pub harnesses: Vec<RoleChoice>,
}
#[derive(Serialize, ToSchema)]
pub struct RoleCatalog {
    pub default_role: String,
    pub roles: Vec<ProjectRole>,
}

pub(crate) struct Evidence {
    pub tasks: Vec<core_plans::DesignTask>,
    done: std::collections::BTreeMap<String, Vec<code_record::ElementTask>>,
}
impl Evidence {
    pub async fn standalone_available(
        &self,
        tx: &mut Tx,
        p: &ProjectId,
    ) -> Result<bool, TurnsError> {
        Ok(Design::screens_in(tx, p).await?.into_iter().any(|e| {
            !self
                .matches(
                    &DesignScreenRef {
                        id: e.id,
                        revision: e.revision,
                    },
                    None,
                    false,
                )
                .is_empty()
        }))
    }
    pub async fn load(tx: &mut Tx, p: &ProjectId) -> Result<Self, TurnsError> {
        let tasks = if Design::stage_view_in(tx, p).await?.stage == Stage::Plans {
            Plans::design_task_evidence_in(tx, p).await?
        } else {
            vec![]
        };
        let done = CodeRecord::element_pins_in(tx, p)
            .await
            .map_err(|e| StorageError::Unavailable(e.to_string()))?;
        Ok(Self { tasks, done })
    }
    pub fn matches(
        &self,
        s: &DesignScreenRef,
        task: Option<&DesignTaskRef>,
        linked: bool,
    ) -> Vec<TaskEvidence> {
        let mut found = Vec::new();
        for t in &self.tasks {
            if task.is_some_and(|v| v != &t.id)
                || (t.draft && (!linked || task.is_none() || !t.live))
            {
                continue;
            }
            let Some(c) = &t.content.contract else {
                continue;
            };
            for pin in &c.elements {
                if pin.id != s.id
                    || pin.revision != s.revision
                    || pin.action == ElementAction::Delete
                {
                    continue;
                }
                let completed = !t.draft
                    && self.done.get(&s.id).is_some_and(|pins| {
                        pins.iter().any(|d| {
                            d.workflow_id.as_str() == t.id.workflow_id
                                && d.version == t.id.version
                                && d.task == t.id.task
                                && d.revision == s.revision
                                && d.file == pin.file
                                && d.action == pin.action
                        })
                    });
                if !t.live && !completed {
                    continue;
                }
                found.push(TaskEvidence {
                    binding: t.id.clone(),
                    workflow_revision: t.workflow_revision,
                    state: if t.draft { "Draft" } else { "Frozen" }.into(),
                    title: t.content.title.clone(),
                    action: pin.action,
                    file: pin.file.clone(),
                    symbol_id: pin.symbol_id.clone(),
                    completed,
                });
            }
        }
        found
    }
    pub async fn require(
        &self,
        tx: &mut Tx,
        p: &ProjectId,
        scope: &ScreenScope,
        linked: bool,
    ) -> Result<Vec<TaskEvidence>, TurnsError> {
        let s = &scope.screen;
        let current = Design::element_in(tx, p, &s.id, None)
            .await?
            .filter(|e| !e.deleted && matches!(e.content, ElementContent::Screen(_)))
            .ok_or(StorageError::NotFound("Screen"))?;
        if current.revision != s.revision {
            return Err(StorageError::RevisionConflict {
                current: current.revision,
                summary: format!("{} changed", s.id),
            }
            .into());
        }
        let facts = self.matches(s, scope.task.as_ref(), linked);
        if facts.is_empty() {
            return Err(TurnsError::InvalidCommand(format!(
                "{} requires a matching task for this design session",
                s.id
            )));
        }
        Ok(facts)
    }
}
impl Turns {
    pub(crate) async fn check_offer(
        tx: &mut Tx,
        p: &ProjectId,
        screens: &mut [OfferedScreen],
        new: bool,
    ) -> Result<(), TurnsError> {
        let ev = Evidence::load(tx, p).await?;
        for chosen in screens {
            let facts = ev.require(tx, p, &chosen.scope(), true).await?;
            if let Some(d) = facts.iter().find(|t| t.state == "Draft") {
                if !new && chosen.workflow_revision != Some(d.workflow_revision) {
                    return Err(StorageError::RevisionConflict {
                        current: d.workflow_revision,
                        summary: "Draft changed. Request a new offer.".into(),
                    }
                    .into());
                }
                chosen.workflow_revision = Some(d.workflow_revision);
            }
        }
        Ok(())
    }
    pub async fn design_targets(
        &self,
        p: &ProjectId,
        filter: TargetFilter,
    ) -> Result<DesignPage, TurnsError> {
        let mut tx = self.storage.reader().begin().await?;
        let ev = Evidence::load(&mut tx, p).await?;
        self.target_page(&mut tx, p, filter, &ev).await
    }
    pub(crate) async fn target_page(
        &self,
        tx: &mut Tx,
        p: &ProjectId,
        filter: TargetFilter,
        ev: &Evidence,
    ) -> Result<DesignPage, TurnsError> {
        let task = match (filter.workflow_id, filter.version, filter.task) {
            (Some(workflow_id), Some(version), Some(task)) => Some(DesignTaskRef {
                workflow_id,
                version,
                task,
            }),
            (None, None, None) => None,
            _ => {
                return Err(TurnsError::InvalidCommand(
                    "Incomplete task reference".into(),
                ));
            }
        };
        let mut elements = Design::screens_in(tx, p).await?;
        elements.sort_by(|a, b| a.id.cmp(&b.id));
        let limit = filter.limit.unwrap_or(25).clamp(1, 100);
        elements.retain(|e| {
            filter.after.as_ref().is_none_or(|a| &e.id > a)
                && filter.screen_id.as_ref().is_none_or(|id| id == &e.id)
                && task.as_ref().is_none_or(|id| {
                    ev.tasks.iter().any(|t| {
                        &t.id == id
                            && t.content
                                .contract
                                .as_ref()
                                .is_some_and(|c| c.elements.iter().any(|pin| pin.id == e.id))
                    })
                })
        });
        let next = (elements.len() > limit).then(|| elements[limit - 1].id.clone());
        elements.truncate(limit);
        let states = self
            .code_record
            .element_states(p, &elements, &[])
            .await
            .map_err(|e| StorageError::Unavailable(e.to_string()))?;
        let mut items = Vec::new();
        for (e, st) in elements.into_iter().zip(states) {
            let ElementContent::Screen(info) = e.content else {
                continue;
            };
            let screen = DesignScreenRef {
                id: e.id,
                revision: e.revision,
            };
            let tasks = ev.matches(&screen, task.as_ref(), false);
            let eligible = !tasks.is_empty();
            items.push(DesignTarget {
                screen,
                name: info.name,
                route: info.route,
                built_revision: st.built_revision,
                behind: st.behind,
                build_state: st.state,
                confirmed: st.confirmed,
                why: st.why,
                implemented_files: st.done,
                eligible,
                reason: (!eligible).then(|| {
                    "Ask the Planner for a matching approved task or a linked Draft offer.".into()
                }),
                tasks,
            })
        }
        Ok(DesignPage { items, next })
    }
    pub async fn conversation_roles(
        &self,
        p: &ProjectId,
        offer: Option<DesignOfferId>,
    ) -> Result<RoleCatalog, TurnsError> {
        let mut tx = self.storage.reader().begin().await?;
        let ev = Evidence::load(&mut tx, p).await?;
        let direct = ev.standalone_available(&mut tx, p).await?;
        // The plan was edited after the offer: its draft revision moved on.
        let mut stale = false;
        let linked = if let Some(id) = offer {
            let mut o = Threads::design_offer_in(&mut tx, &id).await?;
            if Threads::project_in(&mut tx, &o.parent_thread_id).await? != *p {
                return Err(StorageError::NotFound("design offer").into());
            }
            let live = Threads::is_live_in(&mut tx, &o.parent_thread_id).await?;
            let checked = Self::check_offer(&mut tx, p, &mut o.screens, false).await;
            stale = matches!(
                checked,
                Err(TurnsError::Storage(StorageError::RevisionConflict { .. }))
            );
            Some(live && checked.is_ok())
        } else {
            None
        };
        tx.commit().await?;
        let claude = self.projects.agent_setup(p).await?.status.runs_designer();
        let mut roles = vec![];
        for (id, label, icon, tone) in [
            ("planner", "Planner", "layers", "violet"),
            ("ui_ux", "UI/UX Designer", "petals", "rose"),
        ] {
            let designer = id == "ui_ux";
            let mut harnesses = vec![];
            let mut entry_modes = vec![DesignOrigin::Standalone];
            if designer {
                entry_modes.push(DesignOrigin::Linked)
            }
            for kind in ["codex", "claude-code"] {
                let available = self.sessions.harness_available(kind).await?;
                for entry_mode in &entry_modes {
                    if *entry_mode == DesignOrigin::Linked && linked.is_none() {
                        continue;
                    }
                    let problem = if !available {
                        Some(("CLI unavailable", "retry"))
                    } else if designer && kind == "claude-code" && !claude {
                        Some((
                            "Install the Claude UI/UX agent in Project settings.",
                            "settings",
                        ))
                    } else if designer
                        && !if *entry_mode == DesignOrigin::Linked {
                            linked == Some(true)
                        } else {
                            direct
                        }
                    {
                        Some((
                            if *entry_mode == DesignOrigin::Linked && stale {
                                "The plan changed after this offer. \
                                 Ask the Planner for a fresh offer."
                            } else {
                                "Ask the Planner for an eligible task or a fresh offer."
                            },
                            "planner",
                        ))
                    } else {
                        None
                    };
                    harnesses.push(RoleChoice {
                        kind: kind.into(),
                        entry_mode: *entry_mode,
                        available: problem.is_none(),
                        reason: problem.map(|x| x.0.into()),
                        recovery: problem.map(|x| x.1.into()),
                    })
                }
            }
            roles.push(ProjectRole {
                id: id.into(),
                label: label.into(),
                icon_key: icon.into(),
                tone: tone.into(),
                entry_modes,
                harnesses,
            })
        }
        Ok(RoleCatalog {
            default_role: "planner".into(),
            roles,
        })
    }
}
