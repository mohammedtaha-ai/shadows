use super::{
    Extensions, ExtensionsError,
    claude_catalog::ClaudeCatalog,
    native_cli::{NativeProfiles, NativeRequest},
};
use serde::Serialize;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum NativeCli {
    ClaudeCode,
    Codex,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeTab {
    Marketplace,
    Installed,
    Skills,
    Mcp,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeKind {
    Plugin,
    Skill,
    Mcp,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeScope {
    User,
    Project,
    Local,
    Profile,
    Unknown,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeAvailability {
    Ready,
    SetupRequired,
    Unknown,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeStatus {
    Ready,
    Unavailable,
    Timeout,
    Unsupported,
    SetupRequired,
    InvalidOutput,
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in=Query)]
#[serde(deny_unknown_fields)]
pub struct NativeFilter {
    pub tab: NativeTab,
    pub q: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<usize>,
    pub refresh: Option<bool>,
}

#[derive(Clone, Serialize, utoipa::ToSchema)]
pub struct NativeItem {
    pub key: String,
    pub name: String,
    pub description: String,
    pub kind: NativeKind,
    pub marketplace: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub revision: String,
    pub installed: bool,
    pub scope: NativeScope,
    pub availability: NativeAvailability,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct NativePage {
    pub cli: NativeCli,
    pub profile_id: String,
    pub profile_label: String,
    pub snapshot: String,
    pub items: Vec<NativeItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub featured_key: Option<String>,
    pub stale: bool,
    pub status: NativeStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

use super::hash;

struct Snapshot {
    at: Instant,
    id: String,
    items: Vec<NativeItem>,
}

pub(super) struct Catalog {
    pub(super) profiles: NativeProfiles,
    slots: [Mutex<Option<Arc<Snapshot>>>; 4],
}

impl Catalog {
    pub(super) fn new(profiles: NativeProfiles) -> Self {
        Self {
            profiles,
            slots: Default::default(),
        }
    }

    async fn read(
        &self,
        cli: NativeCli,
        request: NativeRequest,
        refresh: bool,
    ) -> (Option<Arc<Snapshot>>, NativeStatus) {
        if cli == NativeCli::Codex {
            return (None, NativeStatus::Unsupported);
        }
        let i = cli as usize * 2 + request as usize;
        let mut slot = self.slots[i].lock().await;
        if !refresh
            && slot
                .as_ref()
                .is_some_and(|s| s.at.elapsed() < Duration::from_secs(60))
        {
            return (slot.clone(), NativeStatus::Ready);
        }
        let profile = self.profiles.id(cli);
        let answer = self
            .profiles
            .run(cli, request)
            .await
            .and_then(|bytes| ClaudeCatalog::decode(&bytes, &profile, request));
        match answer {
            Ok(mut items) => {
                items.sort_by_cached_key(|i| (i.name.to_lowercase(), i.key.clone()));
                let id = uuid::Uuid::new_v4().simple().to_string();
                *slot = Some(Arc::new(Snapshot {
                    at: Instant::now(),
                    id,
                    items,
                }));
                (slot.clone(), NativeStatus::Ready)
            }
            Err(status) => (slot.clone(), status),
        }
    }
}

impl Extensions {
    pub async fn native_page(
        &self,
        cli: NativeCli,
        filter: NativeFilter,
    ) -> Result<NativePage, ExtensionsError> {
        let q = filter.q.as_deref().unwrap_or_default().trim();
        let limit = filter.limit.unwrap_or(40);
        if q.chars().count() > 160 || !(1..=100).contains(&limit) {
            return Err(ExtensionsError::InvalidNative(
                "Invalid search or page size.".into(),
            ));
        }
        let q = q.to_lowercase();
        let (data, status) = match filter.tab {
            NativeTab::Marketplace | NativeTab::Installed => {
                let request = if filter.tab == NativeTab::Marketplace {
                    NativeRequest::Marketplace
                } else {
                    NativeRequest::Installed
                };
                self.native
                    .read(cli, request, filter.refresh.unwrap_or(false))
                    .await
            }
            _ => (None, NativeStatus::Unsupported),
        };
        let profile_id = self.native.profiles.id(cli);
        let snapshot = data.as_ref().map(|d| d.id.clone()).unwrap_or_default();
        let token = |n: usize| {
            format!(
                "{}-{}",
                n,
                hash(&(cli, &profile_id, &snapshot, filter.tab, &q, n))
            )
        };
        let offset = match filter.cursor {
            None => 0,
            Some(cursor) => cursor
                .split_once('-')
                .and_then(|(n, _)| n.parse::<usize>().ok())
                .filter(|n| *n > 0 && token(*n) == cursor)
                .ok_or(ExtensionsError::NativeConflict)?,
        };
        let mut items: Vec<_> = data
            .iter()
            .flat_map(|s| s.items.iter())
            .filter(|i| {
                q.is_empty()
                    || i.name.to_lowercase().contains(&q)
                    || i.description.to_lowercase().contains(&q)
            })
            .skip(offset)
            .take(limit + 1)
            .cloned()
            .collect();
        let next = (items.len() > limit).then(|| token(offset + limit));
        items.truncate(limit);
        let profile_label = match cli {
            NativeCli::ClaudeCode => "Claude Code · User",
            NativeCli::Codex => "Codex · Shadows profile",
        }
        .into();
        let reason = match status {
            NativeStatus::Ready => None,
            NativeStatus::Timeout => Some("The CLI timed out. Refresh to retry."),
            NativeStatus::InvalidOutput => {
                Some("The CLI returned an invalid or oversized catalog.")
            }
            NativeStatus::Unavailable => Some("Check the configured CLI and refresh."),
            NativeStatus::SetupRequired => Some("Complete setup in the CLI and refresh."),
            NativeStatus::Unsupported => {
                Some("This catalog is not supported by the configured CLI.")
            }
        }
        .map(str::to_owned);
        Ok(NativePage {
            cli,
            profile_id,
            profile_label,
            snapshot,
            items,
            next,
            featured_key: None,
            stale: data.is_some() && status != NativeStatus::Ready,
            status,
            reason,
        })
    }
}
