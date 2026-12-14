//! What one native opening receives from the project's saved access: verified
//! copies of the selected skills, resolved again at every open, resume and fork.
//! Claude receives them as a plugin folder per package. Codex loads them from
//! its own installation: the opening names every installed plugin of the
//! profile, enables only the selected skills' packages, and switches off each of
//! their servers and unselected skills.
use super::{
    Extensions, ExtensionsError, Inventory, NativeAccessScope, NativeCli, NativeItem, NativeKind,
    NativeRole, NativeStatus, hash, native_cli::NativeRequest, native_policy::NativePolicy,
};
use core_projects::ProjectId;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where verified copies live under the Shadows home, one folder per content.
const FOLDER: &str = "native-inputs";
/// Plugin names Shadows' own inputs use; a native package with one is left out.
const RESERVED: [&str; 2] = ["shadows", "shadows-skills"];

/// The inputs one opening receives. Plugin folders are operational paths, so
/// this type is never serialized and its Debug names only the selectors.
#[derive(Default)]
pub struct NativeOpening {
    plugins: Vec<String>,
    skills: Vec<String>,
    codex_plugins: Vec<CodexPluginSwitch>,
    codex_disabled_skills: Vec<String>,
    left_out: Vec<LeftOut>,
}

/// One installed Codex plugin as a session names it: `<name>@<marketplace>`,
/// whether it loads, and the servers it carries that stay off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexPluginSwitch {
    pub id: String,
    pub enabled: bool,
    pub disabled_servers: Vec<String>,
}

/// A saved decision this opening did not deliver, and why.
pub struct LeftOut {
    pub item_key: String,
    pub reason: String,
}

impl std::fmt::Debug for NativeOpening {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeOpening")
            .field("skills", &self.skills)
            .field("left_out", &self.left_out.len())
            .finish_non_exhaustive()
    }
}

impl NativeOpening {
    /// Plugin folders holding only the selected skills, as absolute paths.
    pub fn plugins(&self) -> &[String] {
        &self.plugins
    }

    /// The selected skills by their plugin-qualified names.
    pub fn skills(&self) -> &[String] {
        &self.skills
    }

    /// Every installed plugin of the Codex profile, only the selected skills'
    /// packages enabled. Empty for Claude and when nothing is delivered.
    pub fn codex_plugins(&self) -> &[CodexPluginSwitch] {
        &self.codex_plugins
    }

    /// The enabled Codex packages' skills that were not selected, qualified.
    pub fn codex_disabled_skills(&self) -> &[String] {
        &self.codex_disabled_skills
    }

    pub fn left_out(&self) -> &[LeftOut] {
        &self.left_out
    }

    /// How many native items this opening delivers.
    pub fn native_items(&self) -> usize {
        self.skills.len()
    }

    fn leave(&mut self, item_key: &str, reason: &str) {
        self.left_out.push(LeftOut {
            item_key: item_key.to_owned(),
            reason: reason.to_owned(),
        });
    }
}

/// One verified package: its provider name and its selected skills' files.
struct Bundle {
    name: String,
    skills: Vec<(String, Vec<u8>)>,
}

impl Extensions {
    /// The current selection for `role`, verified against the installed
    /// inventory and the files on disk. An item that fails is left out with its
    /// reason: it never broadens access and never refuses the opening. An empty
    /// selection reads no provider inventory.
    pub async fn native_opening(
        &self,
        project: &ProjectId,
        cli: NativeCli,
        role: NativeRole,
    ) -> Result<NativeOpening, ExtensionsError> {
        let mut opening = NativeOpening::default();
        let profile = self.native.profiles.id(cli);
        let (_, stored, off) = self.store.access(project, cli, &profile).await?;
        let grants: Vec<_> = stored.into_iter().filter(|g| g.role == role).collect();
        if grants.is_empty() {
            return Ok(opening);
        }
        let ready = match (cli, &self.home_root, self.native.profiles.resolve(cli)) {
            (NativeCli::ClaudeCode, Some(root), Some((_, home))) => {
                Ok((Some(root.clone()), home.clone()))
            }
            (NativeCli::Codex, _, Some((_, home))) => Ok((None, home.clone())),
            _ => Err("Shadows has no verified folder for native inputs."),
        };
        let (root, home) = match ready {
            Ok(paths) => paths,
            Err(reason) => {
                grants
                    .iter()
                    .for_each(|g| opening.leave(&g.item_key, reason));
                return Ok(opening);
            }
        };
        let (data, status) = self.native.read(cli, NativeRequest::Installed, true).await;
        let Some(snapshot) = data.filter(|_| status == NativeStatus::Ready) else {
            let reason = "The installed inventory is unavailable.";
            grants
                .iter()
                .for_each(|g| opening.leave(&g.item_key, reason));
            return Ok(opening);
        };
        let packages: Vec<_> = grants.iter().map(|g| g.package_key.clone()).collect();
        let generations = self.store.generations(cli, &profile, &packages).await?;
        let mut bundles: BTreeMap<String, Bundle> = BTreeMap::new();
        for grant in &grants {
            let generation = generations.get(&grant.package_key).copied().unwrap_or(0);
            let verified = snapshot
                .items
                .iter()
                .find(|i| i.key == grant.item_key && i.installed)
                .ok_or("The item is no longer installed.")
                .and_then(|item| {
                    if item.revision != grant.item_revision || grant.generation != generation {
                        return Err("Approved for an earlier revision. Review it again.");
                    }
                    let rule = NativePolicy.classify(item, role, cli, &self.native.profiles);
                    if rule.scope != NativeAccessScope::Agent {
                        return Err("Isolated access for this role has not been verified.");
                    }
                    let parent = match item.kind {
                        NativeKind::Plugin => item,
                        NativeKind::Skill => snapshot
                            .items
                            .iter()
                            .find(|p| Some(&p.key) == item.parent_key.as_ref() && p.installed)
                            .ok_or("The package of this skill is not verified.")?,
                        _ => return Err("Only skills reach an opening."),
                    };
                    if parent.inventory != Inventory::Complete || parent.key != grant.package_key {
                        return Err("The package inventory is incomplete.");
                    }
                    if RESERVED.contains(&parent.name.to_lowercase().as_str()) {
                        return Err("The package name collides with Shadows' own inputs.");
                    }
                    let mut skills = Vec::new();
                    for skill in snapshot.items.iter().filter(|s| {
                        s.kind == NativeKind::Skill
                            && s.parent_key.as_ref() == Some(&parent.key)
                            && (item.kind == NativeKind::Plugin || s.key == item.key)
                            && !off.iter().any(|o| {
                                o.role == role && o.plugin_key == parent.key && o.skill_key == s.key
                            })
                    }) {
                        let body = Self::verified_skill(&home, parent, skill)
                            .ok_or("The skill's files no longer match its approval.")?;
                        skills.push((skill.name.clone(), body));
                    }
                    Ok((parent, skills))
                });
            match verified {
                Ok((parent, skills)) => {
                    if !skills.is_empty() {
                        bundles
                            .entry(parent.key.clone())
                            .or_insert_with(|| Bundle {
                                name: parent.name.clone(),
                                skills: Vec::new(),
                            })
                            .skills
                            .extend(skills);
                    }
                }
                Err(reason) => opening.leave(&grant.item_key, reason),
            }
        }
        let mut names = Vec::new();
        let mut delivered = Vec::new();
        for (key, mut bundle) in bundles {
            bundle.skills.sort_by(|a, b| a.0.cmp(&b.0));
            let folder = if names.contains(&bundle.name.to_lowercase()) {
                Err("Two packages with one name cannot share an opening.")
            } else {
                match &root {
                    Some(root) => Self::materialize(root, &bundle)
                        .map(Some)
                        .ok_or("The verified copy could not be written."),
                    None => Ok(None),
                }
            };
            match folder {
                Ok(folder) => {
                    names.push(bundle.name.to_lowercase());
                    opening.plugins.extend(folder);
                    for (skill, _) in &bundle.skills {
                        opening.skills.push(format!("{}:{skill}", bundle.name));
                    }
                    delivered.push(key.clone());
                }
                Err(reason) => {
                    for grant in grants.iter().filter(|g| g.package_key == key) {
                        opening.leave(&grant.item_key, reason);
                    }
                }
            }
        }
        if root.is_none() && !delivered.is_empty() {
            Self::codex_switches(&mut opening, &snapshot.items, &delivered);
        }
        Ok(opening)
    }

    /// Names every installed plugin: an explicit entry in the profile overrides
    /// any default, so a plugin left unnamed would load. Inside each delivered
    /// package every server and every unselected skill is switched off.
    fn codex_switches(opening: &mut NativeOpening, items: &[NativeItem], delivered: &[String]) {
        for plugin in items
            .iter()
            .filter(|i| i.kind == NativeKind::Plugin && i.installed && i.parent_key.is_none())
        {
            let enabled = delivered.contains(&plugin.key);
            let children = items
                .iter()
                .filter(|c| c.parent_key.as_ref() == Some(&plugin.key));
            let mut disabled_servers = Vec::new();
            if enabled {
                for child in children {
                    let qualified = format!("{}:{}", plugin.name, child.name);
                    match child.kind {
                        NativeKind::Mcp => disabled_servers.push(child.name.clone()),
                        NativeKind::Skill if !opening.skills.contains(&qualified) => {
                            opening.codex_disabled_skills.push(qualified)
                        }
                        _ => {}
                    }
                }
            }
            opening.codex_plugins.push(CodexPluginSwitch {
                id: format!("{}@{}", plugin.name, plugin.marketplace),
                enabled,
                disabled_servers,
            });
        }
    }

    /// The skill's `SKILL.md` from the installed package whose content gives the
    /// approved revision. Nothing else of the package is read.
    fn verified_skill(home: &Path, parent: &NativeItem, item: &NativeItem) -> Option<Vec<u8>> {
        let package = home
            .join("plugins")
            .join("cache")
            .join(&parent.marketplace)
            .join(&parent.name);
        NativeItem::unlinked(&package)?.is_dir().then_some(())?;
        for entry in std::fs::read_dir(&package).ok()? {
            let version = entry.ok()?.path();
            let skills = version.join("skills");
            let dir = skills.join(&item.name);
            let folders = [&version, &skills, &dir];
            if !folders
                .iter()
                .all(|f| NativeItem::unlinked(f).is_some_and(|m| m.is_dir()))
            {
                continue;
            }
            let Some(bytes) = NativeItem::bounded_file(&dir.join("SKILL.md")) else {
                continue;
            };
            let Ok(body) = String::from_utf8(bytes.clone()) else {
                continue;
            };
            if hash(&(&parent.revision, &item.key, hash(&body))) == item.revision {
                return Some(bytes);
            }
        }
        None
    }

    /// A folder holding only `bundle`, named by its content, so a reused folder
    /// is the same input. An existing folder with anything else is replaced.
    fn materialize(root: &Path, bundle: &Bundle) -> Option<String> {
        let base = root.join(FOLDER);
        if base.try_exists().ok()? && !NativeItem::unlinked(&base)?.is_dir() {
            return None;
        }
        std::fs::create_dir_all(&base).ok()?;
        NativeItem::unlinked(&base)?;
        let manifest = serde_json::json!({
            "name": bundle.name, "version": "0.0.0",
            "description": "Skills a Shadows project selected",
        })
        .to_string();
        let mut files: Vec<(PathBuf, &[u8])> = vec![(
            Path::new(".claude-plugin/plugin.json").into(),
            manifest.as_bytes(),
        )];
        for (skill, body) in &bundle.skills {
            files.push((Path::new("skills").join(skill).join("SKILL.md"), body));
        }
        let digest: Vec<_> = files
            .iter()
            .map(|(p, b)| (p.to_string_lossy().replace('\\', "/"), hash(&b)))
            .collect();
        let folder = base.join(&hash(&digest)[..32]);
        if !Self::holds_exactly(&folder, &files) {
            let staging = base.join(format!("{}.partial", uuid::Uuid::new_v4().simple()));
            let written = files.iter().try_for_each(|(path, bytes)| {
                let target = staging.join(path);
                std::fs::create_dir_all(target.parent().expect("a file in a folder"))?;
                std::fs::write(target, bytes)
            });
            if written.is_err() {
                let _ = std::fs::remove_dir_all(&staging);
                return None;
            }
            if folder.try_exists().ok()? {
                let _ = std::fs::remove_dir_all(&folder);
            }
            if std::fs::rename(&staging, &folder).is_err() {
                let _ = std::fs::remove_dir_all(&staging);
            }
            if !Self::holds_exactly(&folder, &files) {
                return None;
            }
        }
        folder.to_str().map(str::to_owned)
    }

    /// Whether `folder` holds `files` and nothing else, with no link anywhere.
    fn holds_exactly(folder: &Path, files: &[(PathBuf, &[u8])]) -> bool {
        fn walk(dir: &Path, found: &mut Vec<PathBuf>) -> Option<()> {
            for entry in std::fs::read_dir(dir).ok()? {
                let path = entry.ok()?.path();
                let meta = NativeItem::unlinked(&path)?;
                if meta.is_dir() {
                    walk(&path, found)?;
                } else {
                    found.push(path);
                }
            }
            Some(())
        }
        let mut found = Vec::new();
        if !NativeItem::unlinked(folder).is_some_and(|m| m.is_dir())
            || walk(folder, &mut found).is_none()
        {
            return false;
        }
        found.len() == files.len()
            && files.iter().all(|(path, bytes)| {
                NativeItem::bounded_file(&folder.join(path))
                    .is_some_and(|actual| actual.as_slice() == *bytes)
            })
    }
}
