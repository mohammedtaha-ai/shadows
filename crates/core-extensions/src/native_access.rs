use super::{
    Extensions, ExtensionsError, Inventory, NativeAccessScope, NativeCli, NativeEffect, NativeItem,
    NativeKind, NativeRole, NativeSource, NativeStatus, NativeTiming, native_cli::NativeRequest,
    native_policy::NativePolicy,
};
use core_db::CommandContext;
use core_projects::ProjectId;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessChange {
    pub item_key: String,
    pub item_revision: String,
    pub role: NativeRole,
    pub enabled: bool,
}

#[derive(Deserialize, Serialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessEdit {
    pub command_id: String,
    pub expected_profile: String,
    pub expected_revision: i64,
    pub changes: Vec<AccessChange>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct SavedGrant {
    pub item_key: String,
    pub item_revision: String,
    pub role: NativeRole,
    /// For a plugin, the keys of its skills the person turned off; empty otherwise.
    pub skills_off: Vec<String>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct NativeAccess {
    pub project_id: ProjectId,
    pub cli: NativeCli,
    pub profile_id: String,
    pub revision: i64,
    pub rules: Vec<super::NativeRule>,
    pub saved: Vec<SavedGrant>,
    pub complete: bool,
    pub reason: Option<String>,
}

#[derive(Serialize, Deserialize, utoipa::ToSchema)]
pub struct AccessSaved {
    pub project_id: ProjectId,
    pub cli: NativeCli,
    pub profile_id: String,
    pub revision: i64,
}

/// One enabled decision as stored, with the identity a read compares.
pub(crate) struct StoredGrant {
    pub(crate) item_key: String,
    pub(crate) item_revision: String,
    pub(crate) role: NativeRole,
    pub(crate) package_key: String,
    pub(crate) generation: i64,
}

/// A skill turned off inside a plugin granted to the same role.
pub(crate) struct StoredOff {
    pub(crate) skill_key: String,
    pub(crate) skill_revision: String,
    pub(crate) role: NativeRole,
    pub(crate) plugin_key: String,
}

/// One verified batch as the writer applies it.
pub(crate) struct AccessBatch {
    pub(crate) enables: Vec<VerifiedGrant>,
    pub(crate) disables: Vec<AccessChange>,
    pub(crate) turn_off: Vec<StoredOff>,
    pub(crate) turn_on: Vec<AccessChange>,
}

/// An enable whose live identity was verified outside the writer.
pub(crate) struct VerifiedGrant {
    pub(crate) item_key: String,
    pub(crate) item_revision: String,
    pub(crate) role: NativeRole,
    pub(crate) package_key: String,
    pub(crate) generation: i64,
}

fn identity(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// An installed item a role can be granted. Claude Code's builtin plugins are
/// part of the CLI itself, so no project decides them per role.
fn grantable(cli: NativeCli, item: &NativeItem) -> bool {
    item.installed && NativeSource::of(cli, &item.marketplace) != NativeSource::Builtin
}

impl Extensions {
    pub async fn native_access(
        &self,
        project: &ProjectId,
        cli: NativeCli,
    ) -> Result<NativeAccess, ExtensionsError> {
        self.store.require_project(project).await?;
        let profile = self.native.profiles.id(cli);
        let (revision, stored, off) = self.store.access(project, cli, &profile).await?;
        let (data, status) = self.native.read(cli, NativeRequest::Installed, false).await;
        let complete = status == NativeStatus::Ready && data.is_some();
        let mut rules = Vec::new();
        if let Some(snapshot) = data.filter(|_| complete) {
            let packages: Vec<_> = stored.iter().map(|g| g.package_key.clone()).collect();
            let generations = self.store.generations(cli, &profile, &packages).await?;
            let current = |grant: &StoredGrant, item: &NativeItem, role: NativeRole| {
                let generation = generations.get(&grant.package_key).copied().unwrap_or(0);
                NativePolicy
                    .classify(item, role, cli, &self.native.profiles)
                    .scope
                    == NativeAccessScope::Agent
                    && grant.item_revision == item.revision
                    && grant.generation == generation
            };
            let items: Vec<_> = snapshot
                .items
                .iter()
                .filter(|i| grantable(cli, i))
                .collect();
            for item in Self::plugins_first(&items) {
                for role in [NativeRole::Planner, NativeRole::UiUx] {
                    let mut rule = NativePolicy.classify(item, role, cli, &self.native.profiles);
                    let plugin = item.parent_key.as_ref().and_then(|parent| {
                        let grant = stored
                            .iter()
                            .find(|g| &g.item_key == parent && g.role == role)?;
                        let package = items.iter().find(|i| &i.key == parent)?;
                        (package.kind == NativeKind::Plugin).then_some((grant, *package))
                    });
                    if let Some(grant) = stored
                        .iter()
                        .find(|g| g.item_key == item.key && g.role == role)
                    {
                        if current(grant, item, role) {
                            rule.enabled = true;
                            rule.effective = NativeEffect::Included;
                            rule.applies = NativeTiming::NextOpen;
                        } else {
                            rule.scope = NativeAccessScope::Blocked;
                            rule.applies = NativeTiming::NextOpen;
                            rule.reason =
                                Some("Approved for an earlier revision. Review it again.".into());
                        }
                    } else if let Some((grant, package)) = plugin
                        && item.kind == NativeKind::Skill
                        && current(grant, package, role)
                    {
                        let turned_off = off
                            .iter()
                            .any(|o| o.skill_key == item.key && o.role == role);
                        rule.enabled = !turned_off;
                        rule.effective = match turned_off {
                            true => NativeEffect::Excluded,
                            false => NativeEffect::Included,
                        };
                        rule.applies = NativeTiming::NextOpen;
                    }
                    rules.push(rule);
                }
            }
        }
        Ok(NativeAccess {
            project_id: project.clone(),
            cli,
            profile_id: profile,
            revision,
            rules,
            saved: stored
                .into_iter()
                .map(|g| SavedGrant {
                    skills_off: off
                        .iter()
                        .filter(|o| o.plugin_key == g.item_key && o.role == g.role)
                        .map(|o| o.skill_key.clone())
                        .collect(),
                    item_key: g.item_key,
                    item_revision: g.item_revision,
                    role: g.role,
                })
                .collect(),
            complete,
            reason: (!complete).then(|| {
                "The installed inventory is unavailable. Saved decisions stay revocable.".to_owned()
            }),
        })
    }

    pub async fn set_native_access(
        &self,
        project: &ProjectId,
        cli: NativeCli,
        edit: AccessEdit,
    ) -> Result<AccessSaved, ExtensionsError> {
        Self::native_id(&edit.command_id)?;
        let AccessEdit {
            command_id,
            expected_profile,
            expected_revision,
            mut changes,
        } = edit;
        changes.sort_by(|a, b| (&a.item_key, a.role.tag()).cmp(&(&b.item_key, b.role.tag())));
        let distinct = changes
            .windows(2)
            .all(|w| (w[0].item_key.as_str(), w[0].role) != (w[1].item_key.as_str(), w[1].role));
        if changes.is_empty()
            || changes.len() > 100
            || !distinct
            || changes
                .iter()
                .any(|c| !identity(&c.item_key) || !identity(&c.item_revision))
        {
            return Err(ExtensionsError::InvalidNative(
                "Send 1 to 100 distinct item and role changes.".into(),
            ));
        }
        let ctx = CommandContext::user(
            command_id,
            "extension.native_access",
            json!({"project":project,"cli":cli,"profile":expected_profile,
                "revision":expected_revision,"changes":changes}),
        );
        if let Some(outcome) = self.store.access_replay(&ctx, project).await? {
            return Ok(serde_json::from_str(&outcome)?);
        }
        self.store.require_project(project).await?;
        let profile = self.native.profiles.id(cli);
        if expected_profile != profile {
            return Err(ExtensionsError::NativeConflict);
        }
        let (revision, stored, off) = self.store.access(project, cli, &profile).await?;
        if revision != expected_revision {
            return Err(ExtensionsError::NativeConflict);
        }
        // A revoke and turning a skill back on match saved rows exactly and read
        // no inventory; a grant and turning a skill off are verified first.
        let (mut enables, mut disables, mut turn_on, mut offs) = (vec![], vec![], vec![], vec![]);
        for change in &changes {
            let saved = stored
                .iter()
                .find(|g| g.item_key == change.item_key && g.role == change.role);
            let is_off = off.iter().any(|o| {
                o.skill_key == change.item_key
                    && o.role == change.role
                    && o.skill_revision == change.item_revision
            });
            match (change.enabled, saved) {
                (false, Some(g)) if g.item_revision == change.item_revision => {
                    disables.push(change.clone())
                }
                (false, Some(_)) => return Err(ExtensionsError::NativeConflict),
                (false, None)
                    if stored
                        .iter()
                        .any(|g| g.role == change.role && g.item_key == g.package_key) =>
                {
                    offs.push(change)
                }
                (false, None) => return Err(ExtensionsError::NativeConflict),
                (true, _) if is_off => turn_on.push(change.clone()),
                (true, _) => enables.push(change),
            }
        }
        let (verified, turn_off) = match enables.is_empty() && offs.is_empty() {
            true => (Vec::new(), Vec::new()),
            false => {
                self.verify_enables(cli, &profile, &stored, &off, &enables, &offs)
                    .await?
            }
        };
        let batch = AccessBatch {
            enables: verified,
            disables,
            turn_off,
            turn_on,
        };
        self.store
            .save_access(ctx, project.clone(), cli, profile, expected_revision, batch)
            .await
    }

    /// Each installed plugin followed by its components, then every item that
    /// belongs to no listed plugin, in the snapshot's order otherwise.
    fn plugins_first<'a>(items: &[&'a NativeItem]) -> Vec<&'a NativeItem> {
        let is_plugin = |i: &NativeItem| i.kind == NativeKind::Plugin && i.parent_key.is_none();
        let mut ordered = Vec::with_capacity(items.len());
        for plugin in items.iter().filter(|i| is_plugin(i)) {
            ordered.push(*plugin);
            ordered.extend(
                items
                    .iter()
                    .filter(|c| c.parent_key.as_ref() == Some(&plugin.key)),
            );
        }
        for item in items {
            if !ordered.iter().any(|o| o.key == item.key) {
                ordered.push(*item);
            }
        }
        ordered
    }

    /// Checks every enable, and every skill to turn off inside a granted plugin,
    /// against current verified inventory before any deletion runs.
    async fn verify_enables(
        &self,
        cli: NativeCli,
        profile: &str,
        stored: &[StoredGrant],
        off: &[StoredOff],
        enables: &[&AccessChange],
        offs: &[&AccessChange],
    ) -> Result<(Vec<VerifiedGrant>, Vec<StoredOff>), ExtensionsError> {
        let (data, status) = self.native.read(cli, NativeRequest::Installed, false).await;
        let snapshot = data
            .filter(|_| status == NativeStatus::Ready)
            .ok_or_else(|| {
                ExtensionsError::InvalidNative(
                    "The installed inventory is unavailable. Refresh it and try again.".into(),
                )
            })?;
        let mut turn_off = Vec::with_capacity(offs.len());
        for change in offs {
            let skill = snapshot
                .items
                .iter()
                .find(|i| i.key == change.item_key && grantable(cli, i))
                .filter(|i| i.kind == NativeKind::Skill && i.revision == change.item_revision)
                .ok_or(ExtensionsError::NativeConflict)?;
            let plugin_key = skill
                .parent_key
                .clone()
                .filter(|p| {
                    stored
                        .iter()
                        .any(|g| &g.item_key == p && g.role == change.role)
                })
                .ok_or(ExtensionsError::NativeConflict)?;
            if !snapshot.items.iter().any(|p| {
                p.key == plugin_key
                    && p.kind == NativeKind::Plugin
                    && stored.iter().any(|g| {
                        g.item_key == p.key
                            && g.role == change.role
                            && g.item_revision == p.revision
                    })
            }) {
                return Err(ExtensionsError::NativeConflict);
            }
            if off
                .iter()
                .any(|o| o.skill_key == change.item_key && o.role == change.role)
            {
                return Err(ExtensionsError::NativeConflict);
            }
            turn_off.push(StoredOff {
                skill_key: change.item_key.clone(),
                skill_revision: change.item_revision.clone(),
                role: change.role,
                plugin_key,
            });
        }
        let mut verified = Vec::with_capacity(enables.len());
        for change in enables {
            if stored.iter().any(|g| {
                g.item_key == change.item_key
                    && g.role == change.role
                    && g.item_revision == change.item_revision
            }) {
                return Err(ExtensionsError::NativeConflict);
            }
            let item = snapshot
                .items
                .iter()
                .find(|i| i.key == change.item_key && grantable(cli, i))
                .ok_or(ExtensionsError::NativeConflict)?;
            if item.revision != change.item_revision {
                return Err(ExtensionsError::NativeConflict);
            }
            let package_key = match &item.parent_key {
                None => {
                    let component_granted = stored.iter().any(|g| {
                        g.package_key == item.key && g.item_key != item.key && g.role == change.role
                    }) || enables.iter().any(|o| {
                        o.role == change.role
                            && snapshot.items.iter().any(|i| {
                                i.key == o.item_key && i.parent_key == Some(item.key.clone())
                            })
                    });
                    if component_granted {
                        return Err(ExtensionsError::InvalidNative(
                            "A package and its component cannot be granted to one role.".into(),
                        ));
                    }
                    item.key.clone()
                }
                Some(parent) => {
                    let package = snapshot
                        .items
                        .iter()
                        .find(|i| i.key == *parent && i.installed)
                        .ok_or_else(|| {
                            ExtensionsError::InvalidNative(
                                "The package of this component is not installed.".into(),
                            )
                        })?;
                    let whole_package = enables
                        .iter()
                        .any(|o| o.item_key == *parent && o.role == change.role)
                        || stored
                            .iter()
                            .any(|g| g.item_key == *parent && g.role == change.role);
                    if package.inventory != Inventory::Complete || whole_package {
                        return Err(ExtensionsError::InvalidNative(
                            "A package and its component cannot be granted to one role.".into(),
                        ));
                    }
                    parent.clone()
                }
            };
            let rule = NativePolicy.classify(item, change.role, cli, &self.native.profiles);
            if rule.scope != NativeAccessScope::Agent {
                return Err(ExtensionsError::InvalidNative(rule.reason.unwrap_or_else(
                    || "This item cannot be granted to this role.".into(),
                )));
            }
            verified.push(VerifiedGrant {
                item_key: change.item_key.clone(),
                item_revision: change.item_revision.clone(),
                role: change.role,
                package_key,
                generation: 0,
            });
        }
        let packages: Vec<_> = verified.iter().map(|v| v.package_key.clone()).collect();
        let generations = self.store.generations(cli, profile, &packages).await?;
        for grant in &mut verified {
            grant.generation = generations.get(&grant.package_key).copied().unwrap_or(0);
        }
        Ok((verified, turn_off))
    }
}
