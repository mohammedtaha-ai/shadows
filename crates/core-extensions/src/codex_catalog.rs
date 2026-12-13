use super::hash;
use super::native_catalog::{
    NativeAvailability, NativeCli, NativeItem, NativeKind, NativeScope, NativeStatus,
};
use super::native_cli::NativeRequest;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) struct CodexCatalog;

impl CodexCatalog {
    pub(super) fn decode(
        bytes: &[u8],
        profile: &str,
        request: NativeRequest,
    ) -> Result<Vec<NativeItem>, NativeStatus> {
        let doc: Value = serde_json::from_slice(bytes).map_err(|_| NativeStatus::InvalidOutput)?;
        let unsupported = NativeStatus::Unsupported;
        let installed = doc["installed"].as_array().ok_or(unsupported)?;
        let available = doc["available"].as_array().ok_or(unsupported)?;
        let mut rows = BTreeMap::new();
        for (is_installed, items) in [(true, installed), (false, available)] {
            if !is_installed && request == NativeRequest::Installed {
                continue;
            }
            for v in items {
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
                let scope = NativeScope::Profile;
                let key = hash(&(
                    NativeCli::Codex,
                    profile,
                    market,
                    &v["source"],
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
                    location: v["source"]["path"].as_str().map(Into::into),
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
                });
            }
        }
        Ok(rows.into_values().collect())
    }
}
