use super::hash;
use super::native_catalog::{
    NativeAvailability, NativeCli, NativeItem, NativeKind, NativeScope, NativeStatus,
};
use super::native_cli::NativeRequest;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) struct CodexCatalog;

/// The file `codex plugin add` writes beside a remote plugin's cached versions.
const REMOTE_MARKER: &str = ".codex-remote-plugin-install.json";

impl CodexCatalog {
    /// Projects a `plugin list --json` answer. An installed read lists the
    /// profile's configured marketplaces without OpenAI's remote catalog, so
    /// `home` adds the remote installs the profile's cache records.
    pub(super) fn decode(
        bytes: &[u8],
        profile: &str,
        request: NativeRequest,
        home: Option<&Path>,
    ) -> Result<Vec<NativeItem>, NativeStatus> {
        let doc: Value = serde_json::from_slice(bytes).map_err(|_| NativeStatus::InvalidOutput)?;
        let unsupported = NativeStatus::Unsupported;
        let installed = doc["installed"].as_array().ok_or(unsupported)?;
        let available = doc["available"].as_array().ok_or(unsupported)?;
        let cached = match (request, home) {
            (NativeRequest::Installed, Some(home)) => Self::remote_installs(home),
            _ => Vec::new(),
        };
        let listed = installed.iter().map(|v| (true, v, None));
        let remote = cached.iter().map(|(v, path)| (true, v, Some(path)));
        let offered = available
            .iter()
            .filter(|_| request != NativeRequest::Installed)
            .map(|v| (false, v, None));
        let mut rows = BTreeMap::new();
        for (is_installed, v, cache) in listed.chain(remote).chain(offered) {
            let name = v["name"].as_str().ok_or(unsupported)?;
            let market = v["marketplaceName"].as_str().ok_or(unsupported)?;
            let id = v["pluginId"].as_str().ok_or(unsupported)?;
            if name.is_empty()
                || market.is_empty()
                || id != format!("{name}@{market}")
                || id.len() > 512
                || id.contains(['/', '\\'])
                || id.chars().any(char::is_control)
                || v["installed"].as_bool().is_none()
                || (is_installed && v["installed"] != true)
            {
                return Err(unsupported);
            }
            let version = v["version"]
                .as_str()
                .filter(|v| !v.is_empty() && v.len() <= 128)
                .map(str::to_owned);
            // A remote install loads only when the session's plugins table turns
            // its `<name>@<marketplace>` key on, so it is scoped to the profile as
            // a local one is.
            let named = |field: &str| {
                v["source"][field]
                    .as_str()
                    .is_some_and(|value| !value.is_empty())
            };
            let source_known = (v["source"]["source"] == "local" && named("path"))
                || (v["source"]["source"] == "remote" && named("id"));
            let scope = if source_known {
                NativeScope::Profile
            } else {
                NativeScope::Unknown
            };
            let key = hash(&(
                NativeCli::Codex,
                profile,
                market,
                &v["source"],
                &v["marketplaceSource"],
                name,
                scope,
                NativeKind::Plugin,
            ));
            let revision = hash(&(
                &key,
                &version,
                &v["enabled"],
                &v["installPolicy"],
                &v["authPolicy"],
            ));
            rows.entry(key.clone()).or_insert_with(|| NativeItem {
                inventory: super::Inventory::Unknown,
                location: cache
                    .cloned()
                    .or_else(|| v["source"]["path"].as_str().map(Into::into)),
                project: None,
                skillless: false,
                key,
                revision,
                version,
                scope,
                installed: v["installed"] == true,
                name: name.into(),
                marketplace: market.into(),
                description: String::new(),
                kind: NativeKind::Plugin,
                parent_key: None,
                availability: NativeAvailability::Ready,
                reason: None,
                install_count: None,
                publisher: None,
            });
        }
        Ok(rows.into_values().collect())
    }

    /// Remote installs as the CLI lists them (`source` names the remote id), each
    /// with its one cached version folder. Read from
    /// `plugins/cache/<marketplace>/<name>/`: a folder without the marker, with
    /// more than one version or with a manifest naming another plugin is skipped.
    fn remote_installs(home: &Path) -> Vec<(Value, PathBuf)> {
        let cache = home.join("plugins").join("cache");
        let folders = |dir: &Path| -> Vec<(String, PathBuf)> {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return Vec::new();
            };
            entries
                .flatten()
                .take(256)
                .filter_map(|e| {
                    let path = e.path();
                    let name = path.file_name()?.to_str()?.to_owned();
                    NativeItem::unlinked(&path)?
                        .is_dir()
                        .then_some((name, path))
                })
                .collect()
        };
        let mut rows = Vec::new();
        for (market, market_dir) in folders(&cache) {
            for (name, package) in folders(&market_dir) {
                let Some(marker) = NativeItem::bounded_file(&package.join(REMOTE_MARKER))
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                else {
                    continue;
                };
                let Some(remote) = marker["remote_plugin_id"].as_str().filter(|s| {
                    !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
                }) else {
                    continue;
                };
                let versions = folders(&package);
                let [(_, version)] = versions.as_slice() else {
                    continue;
                };
                let manifest = NativeItem::bounded_file(&version.join(".codex-plugin/plugin.json"))
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
                let Some(manifest) = manifest.filter(|m| m["name"] == name.as_str()) else {
                    continue;
                };
                rows.push((
                    json!({
                        "pluginId": format!("{name}@{market}"),
                        "name": name,
                        "marketplaceName": market,
                        "version": manifest["version"],
                        "installed": true,
                        "source": {"source": "remote", "id": remote},
                    }),
                    version.clone(),
                ));
            }
        }
        rows
    }

    pub(super) fn confirms_change(bytes: &[u8], item: &NativeItem, install: bool) -> bool {
        let Ok(doc) = serde_json::from_slice::<Value>(bytes) else {
            return false;
        };
        doc["pluginId"] == format!("{}@{}", item.name, item.marketplace)
            && doc["name"] == item.name
            && doc["marketplaceName"] == item.marketplace
            && (!install || doc["version"].as_str() == item.version.as_deref())
    }
}
