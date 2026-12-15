use super::hash;
use super::native_catalog::{
    NativeAvailability, NativeCli, NativeItem, NativeKind, NativeScope, NativeStatus,
};
use super::native_cli::NativeRequest;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) struct ClaudeCatalog;
const BAD: NativeStatus = NativeStatus::InvalidOutput;

impl ClaudeCatalog {
    pub(super) fn decode(
        bytes: &[u8],
        profile: &str,
        request: NativeRequest,
    ) -> Result<Vec<NativeItem>, NativeStatus> {
        let doc: Value = serde_json::from_slice(bytes).map_err(|_| BAD)?;
        let (installed, available) = match request {
            NativeRequest::Marketplace => (
                doc["installed"].as_array().ok_or(BAD)?,
                Some(doc["available"].as_array().ok_or(BAD)?),
            ),
            NativeRequest::Installed => (doc.as_array().ok_or(BAD)?, None),
        };
        let mut rows = BTreeMap::new();
        for v in installed {
            let id = v["id"].as_str().ok_or(BAD)?;
            let scope = match v["scope"].as_str() {
                Some("user") => NativeScope::User,
                Some("local") => NativeScope::Local,
                Some("project") => NativeScope::Project,
                _ => NativeScope::Unknown,
            };
            let item = plugin(profile, id, scope, Some(v))?;
            let project = item.project.clone();
            if rows.insert((id, scope as usize, project), item).is_some() {
                return Err(BAD);
            }
        }
        for v in available.into_iter().flatten() {
            let id = v["pluginId"].as_str().ok_or(BAD)?;
            let scope = NativeScope::User;
            let mut item = plugin(profile, id, scope, None)?;
            if v["name"] != item.name || v["marketplaceName"] != item.marketplace {
                return Err(BAD);
            }
            item.description = v["description"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(1024)
                .collect();
            let row = rows
                .entry((id, scope as usize, None))
                .or_insert(item.clone());
            row.description = item.description;
            row.install_count = v["installCount"].as_u64();
            row.publisher = publisher(&v["source"]);
            row.revision = hash(&(&row.revision, &v["source"], &v["version"]));
        }
        Ok(rows.into_values().collect())
    }
}

/// The GitHub owner from `source.repo` (`owner/name`) or a github.com `source.url`.
fn publisher(source: &Value) -> Option<String> {
    let owner = match source["repo"].as_str() {
        Some(repo) => repo.split('/').next(),
        None => source["url"]
            .as_str()?
            .strip_prefix("https://github.com/")
            .and_then(|rest| rest.split('/').next()),
    }?;
    let valid = (1..=39).contains(&owner.len())
        && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    valid.then(|| owner.to_owned())
}

fn plugin(
    profile: &str,
    id: &str,
    scope: NativeScope,
    installed: Option<&Value>,
) -> Result<NativeItem, NativeStatus> {
    let (name, market) = id.rsplit_once('@').ok_or(BAD)?;
    if id.len() > 512
        || name.is_empty()
        || market.is_empty()
        || id.contains(['/', '\\'])
        || id.chars().any(char::is_control)
    {
        return Err(BAD);
    }
    // A project or local install belongs to the folder it names, so the same
    // plugin installed for two projects is two items.
    let project = installed
        .filter(|_| matches!(scope, NativeScope::Project | NativeScope::Local))
        .and_then(|v| v["projectPath"].as_str())
        .filter(|p| !p.is_empty() && p.len() <= 4096 && !p.chars().any(char::is_control))
        .map(std::path::PathBuf::from);
    let identity = (
        NativeCli::ClaudeCode,
        profile,
        market,
        name,
        scope,
        NativeKind::Plugin,
    );
    let key = match &project {
        Some(path) => hash(&(identity, path)),
        None => hash(&identity),
    };
    let version = installed
        .and_then(|v| v["version"].as_str())
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .map(str::to_owned);
    let revision = hash(&(
        &key,
        &version,
        installed.map(|v| (&v["installedAt"], &v["lastUpdated"])),
    ));
    Ok(NativeItem {
        inventory: super::Inventory::Unknown,
        location: installed
            .and_then(|v| v["installPath"].as_str())
            .map(Into::into),
        project,
        skillless: false,
        key,
        revision,
        scope,
        version,
        name: name.into(),
        description: String::new(),
        marketplace: market.into(),
        kind: NativeKind::Plugin,
        parent_key: None,
        installed: installed.is_some(),
        availability: NativeAvailability::Ready,
        reason: None,
        install_count: None,
        publisher: None,
    })
}
