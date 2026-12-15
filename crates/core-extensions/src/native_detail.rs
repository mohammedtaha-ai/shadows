use super::{
    Extensions, ExtensionsError, NativeAction, NativeAvailability, NativeCli, NativeItem,
    NativeKind, NativeRole, NativeStatus, hash, native_cli::NativeRequest,
    native_policy::NativePolicy,
};
use serde_json::Value;
use std::{collections::BTreeSet, io::Read, path::Path};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Inventory {
    Complete,
    Unknown,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct NativeDetail {
    pub item: NativeItem,
    pub profile_id: String,
    pub profile_label: String,
    pub components: Vec<NativeItem>,
    pub inventory: Inventory,
    pub actions: Vec<NativeAction>,
    pub impact: String,
    pub reason: Option<String>,
}

impl Extensions {
    pub async fn native_detail(
        &self,
        cli: NativeCli,
        key: &str,
    ) -> Result<NativeDetail, ExtensionsError> {
        if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ExtensionsError::InvalidNative(
                "Invalid extension identity.".into(),
            ));
        }
        for request in [NativeRequest::Installed, NativeRequest::Marketplace] {
            let (data, status) = self.native.read(cli, request, false).await;
            if status != NativeStatus::Ready {
                continue;
            }
            let Some(data) = data else { continue };
            if let Some(item) = data.items.iter().find(|i| i.key == key) {
                let components = data
                    .items
                    .iter()
                    .filter(|i| i.parent_key.as_deref() == Some(key))
                    .cloned()
                    .collect();
                let policy = NativePolicy.classify(item, NativeRole::Planner, cli);
                let inventory = item.inventory;
                return Ok(NativeDetail {
                    item: item.clone(),
                    inventory,
                    components,
                    profile_id: self.native.profiles.id(cli),
                    profile_label: cli.label(),
                    actions: self.actions(cli, item, &data.items),
                    reason: item.reason.clone().or(policy.reason),
                    impact: "Native changes affect the provider profile outside Shadows.".into(),
                });
            }
        }
        Err(ExtensionsError::NotFound)
    }
}

impl NativeItem {
    pub(super) fn inspect(&mut self, home: &Path, cli: NativeCli) -> Vec<Self> {
        if !self.installed {
            return vec![];
        }
        let mut descriptions = std::collections::BTreeMap::new();
        let root = package_root(self, home);
        let Some(entries) = root
            .as_ref()
            .and_then(|root| components(self, root, cli, &mut descriptions))
        else {
            self.availability = NativeAvailability::Unknown;
            self.reason = Some("Component inventory could not be verified.".into());
            // A package with no SKILL.md anywhere has no skill to grant, whatever
            // else of it could not be verified.
            self.skillless = root.is_some_and(|root| holds_no_skill(&root));
            return vec![];
        };
        self.skillless = !entries.iter().any(|(kind, ..)| *kind == NativeKind::Skill);
        self.inventory = Inventory::Complete;
        self.revision = hash(&(&self.revision, &entries));
        entries
            .into_iter()
            .map(|(kind, name, digest)| {
                let key = hash(&(&self.key, kind, &name));
                let revision = hash(&(&self.revision, &key, digest));
                Self {
                    description: descriptions.remove(&key).unwrap_or_default(),
                    key,
                    kind,
                    name,
                    revision,
                    parent_key: Some(self.key.clone()),
                    location: None,
                    ..self.clone()
                }
            })
            .collect()
    }

    /// A path's metadata when it is neither a link nor a reparse point.
    pub(super) fn unlinked(path: &Path) -> Option<std::fs::Metadata> {
        checked(path)
    }

    /// A regular file of at most 64 KiB under the same link refusal.
    pub(super) fn bounded_file(path: &Path) -> Option<Vec<u8>> {
        read(path)
    }
}

/// The installed package's own version folder, `plugins/cache/<market>/<name>/<version>`
/// under the profile home, with no link on the way.
fn package_root(item: &NativeItem, home: &Path) -> Option<std::path::PathBuf> {
    let path = item.location.as_ref()?;
    let cache = home.join("plugins").join("cache");
    let relative = path.strip_prefix(&cache).ok()?;
    let pieces = relative
        .iter()
        .map(|s| s.to_str())
        .collect::<Option<Vec<_>>>()?;
    let [market, name, version] = pieces.as_slice() else {
        return None;
    };
    if *market != item.marketplace
        || *name != item.name
        || !pieces.iter().all(|s| safe_name(s))
        || !checked(home)?.is_dir()
    {
        return None;
    }
    let mut root = home.to_owned();
    for part in ["plugins", "cache", market, name, version] {
        root.push(part);
        if !checked(&root)?.is_dir() {
            return None;
        }
    }
    if !dunce::canonicalize(&root)
        .ok()?
        .starts_with(dunce::canonicalize(home).ok()?)
    {
        return None;
    }
    Some(root)
}

/// Whether a bounded walk of the package finds no `SKILL.md`; a link, an
/// unreadable folder or more than 4096 entries leaves it undecided (false).
fn holds_no_skill(root: &Path) -> bool {
    fn walk(dir: &Path, depth: usize, seen: &mut usize) -> Option<bool> {
        for entry in std::fs::read_dir(dir).ok()? {
            let path = entry.ok()?.path();
            *seen += 1;
            if *seen > 4096 || path.file_name()? == "SKILL.md" {
                return Some(false);
            }
            if checked(&path)?.is_dir() && (depth == 0 || !walk(&path, depth - 1, seen)?) {
                return Some(false);
            }
        }
        Some(true)
    }
    walk(root, 8, &mut 0).unwrap_or(false)
}

fn components(
    item: &mut NativeItem,
    root: &Path,
    cli: NativeCli,
    descriptions: &mut std::collections::BTreeMap<String, String>,
) -> Option<Vec<(NativeKind, String, String)>> {
    let folder = match cli {
        NativeCli::ClaudeCode => ".claude-plugin",
        NativeCli::Codex => ".codex-plugin",
    };
    let meta = root.join(folder);
    if !checked(&meta)?.is_dir() {
        return None;
    }
    let manifest: Value = serde_json::from_slice(&read(&meta.join("plugin.json"))?).ok()?;
    if manifest["name"] != item.name
        || (!manifest["skills"].is_null()
            && !matches!(manifest["skills"].as_str(), Some("./skills" | "./skills/")))
    {
        return None;
    }
    // The CLI's available list leaves installed plugins out, so an installed
    // plugin's only description is the one its own manifest carries.
    if item.description.is_empty() {
        item.description = manifest["description"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(1024)
            .collect();
    }
    let mut entries = Vec::new();
    let skills = root.join("skills");
    if skills.try_exists().ok()? {
        if !checked(&skills)?.is_dir() {
            return None;
        }
        for entry in std::fs::read_dir(skills).ok()? {
            let dir = entry.ok()?.path();
            let name = dir.file_name()?.to_str()?;
            if !safe_name(name) || !checked(&dir)?.is_dir() || entries.len() >= 128 {
                return None;
            }
            let body = String::from_utf8(read(&dir.join("SKILL.md"))?).ok()?;
            let normalized = body.replace("\r\n", "\n");
            let front = normalized.strip_prefix("---\n")?.split_once("\n---")?.0;
            let docs = yaml_rust2::YamlLoader::load_from_str(front).ok()?;
            if docs.first()?["name"].as_str() != Some(name) {
                return None;
            }
            if let Some(text) = docs.first()?["description"].as_str() {
                descriptions.insert(
                    hash(&(&item.key, NativeKind::Skill, name)),
                    text.chars()
                        .filter(|c| !c.is_control())
                        .take(1024)
                        .collect(),
                );
            }
            entries.push((NativeKind::Skill, name.to_owned(), hash(&body)));
        }
    }
    let mcp = root.join(".mcp.json");
    let external = if mcp.try_exists().ok()? {
        Some(serde_json::from_slice::<Value>(&read(&mcp)?).ok()?)
    } else {
        None
    };
    let mut names = BTreeSet::new();
    for source in [manifest.get("mcpServers"), external.as_ref()]
        .into_iter()
        .flatten()
    {
        if source == "./.mcp.json" && external.is_some() {
            continue;
        }
        for (name, v) in source.get("mcpServers").unwrap_or(source).as_object()? {
            if !safe_name(name)
                || !names.insert(name.to_lowercase())
                || entries.len() >= 128
                || !v.is_object()
            {
                return None;
            }
            entries.push((NativeKind::Mcp, name.clone(), hash(v)));
        }
    }
    entries.sort_by_cached_key(|(kind, name, _)| (*kind as usize, name.clone()));
    (!entries.is_empty()).then_some(entries)
}

fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_+.".contains(&b))
}

fn checked(path: &Path) -> Option<std::fs::Metadata> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    #[cfg(windows)]
    if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 {
        return None;
    }
    (!meta.is_symlink()).then_some(meta)
}

fn read(path: &Path) -> Option<Vec<u8>> {
    if !checked(path)?.is_file() {
        return None;
    }
    let mut bytes = vec![];
    std::fs::File::open(path)
        .ok()?
        .take(65537)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= 65536).then_some(bytes)
}
