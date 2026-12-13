//! Designer reads join recorded requirements with the current project on disk.
use crate::{TargetFilter, Turns, TurnsError, design_targets::Evidence};
use core_db::StorageError;
use core_design::Design;
use core_grants::{Grant, Grants};
use core_threads::{DesignOrigin, DesignScreenRef, Threads};
use serde_json::{Value, json};

impl Turns {
    pub async fn design_screens(
        &self,
        g: &Grant,
        filter: TargetFilter,
    ) -> Result<Value, TurnsError> {
        self.screen_evidence(g, filter, None).await
    }

    pub async fn design_screen_context(
        &self,
        g: &Grant,
        screen: DesignScreenRef,
    ) -> Result<Value, TurnsError> {
        let filter = TargetFilter {
            screen_id: Some(screen.id.clone()),
            ..Default::default()
        };
        self.screen_evidence(g, filter, Some(screen)).await
    }

    async fn screen_evidence(
        &self,
        g: &Grant,
        filter: TargetFilter,
        requested: Option<DesignScreenRef>,
    ) -> Result<Value, TurnsError> {
        let thread = g
            .thread_id
            .as_ref()
            .ok_or(StorageError::NotFound("designer"))?;
        let mut tx = self.storage.reader().begin().await?;
        Grants::check_designer_in(&mut tx, g, thread)
            .await
            .map_err(|e| TurnsError::InvalidCommand(e.to_string()))?;
        let row = Threads::get_in(&mut tx, thread).await?;
        let linked = row.design_origin == Some(DesignOrigin::Linked);
        let p = &g.project_id;
        let ev = Evidence::load(&mut tx, p).await?;
        let page = self.target_page(&mut tx, p, filter, &ev).await?;
        let mut items = Vec::new();
        for mut target in page.items {
            let selection = row.targets.iter().find(|s| s.screen == target.screen);
            if let Some(selected) = selection {
                target.tasks = ev.matches(&selected.screen, selected.task.as_ref(), linked);
                target.eligible = !target.tasks.is_empty();
                if target.eligible {
                    target.reason = None
                }
            }
            let mut item = json!(target);
            item["selected"] = json!(selection.is_some());
            let element = Design::element_in(&mut tx, p, &target.screen.id, None).await?;
            item["content"] = json!(element.map(|e| e.content));
            if let Some(expected) = &requested {
                let binding = selection
                    .filter(|s| &s.screen == expected)
                    .ok_or(StorageError::NotFound("selected Screen revision"))?;
                let facts = ev.require(&mut tx, p, binding, linked).await?;
                let requirements: Vec<_> = ev
                    .tasks
                    .iter()
                    .filter(|t| facts.iter().any(|f| f.binding == t.id))
                    .map(|t| {
                        json!({
                            "ref": t.id, "goal": t.content.goal, "acceptance": t.content.acceptance
                        })
                    })
                    .collect();
                item["requirements"] = json!(requirements);
                tx.commit().await?;
                let files: std::collections::BTreeSet<_> = target
                    .implemented_files
                    .iter()
                    .map(|f| &f.file)
                    .chain(facts.iter().map(|f| &f.file))
                    .collect();
                let mut availability = Vec::new();
                for file in files {
                    let available = self.code.read_source(p, file, 1, 1).await.is_ok();
                    availability.push(json!({"file":file,"available":available}));
                }
                item["source"] = json!(availability);
                return Ok(item);
            }
            items.push(item);
        }
        if requested.is_some() {
            return Err(StorageError::NotFound("selected Screen").into());
        }
        Ok(json!({"items":items,"next":page.next}))
    }
}
