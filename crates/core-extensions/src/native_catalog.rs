use super::{
    Extensions, ExtensionsError,
    claude_catalog::ClaudeCatalog,
    codex_catalog::CodexCatalog,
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

impl NativeCli {
    pub(super) fn label(self) -> String {
        match self {
            Self::ClaudeCode => "Claude Code · User",
            Self::Codex => "Codex · Shadows profile",
        }
        .into()
    }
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
    /// One marketplace by its exact name.
    pub marketplace: Option<String>,
    pub order: Option<NativeOrder>,
}

#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeOrder {
    #[default]
    Name,
    /// By the CLI's reported installs, descending; rows without a count follow.
    Installs,
}

/// Who publishes a marketplace, in the order the catalog shows them.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeSource {
    Official,
    Directory,
    Local,
    /// Plugins the CLI ships itself; never a marketplace the person added.
    Builtin,
}

impl NativeSource {
    /// The one place a marketplace name decides its publisher section.
    pub(super) fn of(cli: NativeCli, marketplace: &str) -> Self {
        match (cli, marketplace) {
            (NativeCli::ClaudeCode, "claude-plugins-official") => Self::Official,
            (NativeCli::ClaudeCode, "anthropic-plugin-directory") => Self::Directory,
            (NativeCli::ClaudeCode, "builtin") => Self::Builtin,
            (NativeCli::Codex, "openai-curated-remote") => Self::Official,
            _ => Self::Local,
        }
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct NativeMarketplace {
    pub name: String,
    pub source: NativeSource,
    /// Plugins the marketplace lists in the snapshot, installed ones included.
    pub available: usize,
    pub installed: usize,
}

#[derive(Clone, Serialize, utoipa::ToSchema)]
pub struct NativeItem {
    #[serde(skip)]
    pub(super) inventory: super::Inventory,
    #[serde(skip)]
    pub(super) location: Option<std::path::PathBuf>,
    /// The project folder a project or local install names; none for others.
    #[serde(skip)]
    pub(super) project: Option<std::path::PathBuf>,
    /// The installed package folder holds no skill, so it has none to grant.
    #[serde(skip)]
    pub(super) skillless: bool,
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
    /// The CLI's own install count, never computed here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_count: Option<u64>,
    /// The GitHub owner named by the item's source; none for other sources.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct NativePage {
    pub cli: NativeCli,
    pub profile_id: String,
    pub profile_label: String,
    pub snapshot: String,
    pub items: Vec<NativeItem>,
    pub marketplaces: Vec<NativeMarketplace>,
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

pub(super) struct Snapshot {
    id: String,
    pub(super) items: Vec<NativeItem>,
}

#[derive(Default)]
struct Slot {
    snapshot: Option<Arc<Snapshot>>,
    last: Option<(Instant, NativeStatus)>,
}

pub(super) struct Catalog {
    pub(super) writes: [Mutex<()>; 2],
    pub(super) profiles: Arc<NativeProfiles>,
    slots: [Arc<Mutex<Slot>>; 4],
}

impl Catalog {
    pub(super) fn new(profiles: NativeProfiles) -> Self {
        Self {
            profiles: Arc::new(profiles),
            writes: Default::default(),
            slots: Default::default(),
        }
    }

    pub(super) async fn invalidate(&self, cli: NativeCli) {
        for request in [NativeRequest::Installed, NativeRequest::Marketplace] {
            *self.slots[cli as usize * 2 + request as usize].lock().await = Slot::default();
        }
    }

    pub(super) async fn read(
        &self,
        cli: NativeCli,
        request: NativeRequest,
        refresh: bool,
    ) -> (Option<Arc<Snapshot>>, NativeStatus) {
        let i = cli as usize * 2 + request as usize;
        let requested = Instant::now();
        let mut slot = self.slots[i].clone().lock_owned().await;
        if let Some((at, status)) = slot.last
            && (at >= requested
                || (!refresh
                    && status == NativeStatus::Ready
                    && at.elapsed() < Duration::from_secs(60)))
        {
            return (slot.snapshot.clone(), status);
        }
        let profiles = self.profiles.clone();
        // A dropped HTTP waiter must not cancel pipe draining or tree reaping.
        tokio::spawn(async move {
            let profile = profiles.id(cli);
            let answer = profiles
                .run(cli, request)
                .await
                .and_then(|bytes| match cli {
                    NativeCli::ClaudeCode => ClaudeCatalog::decode(&bytes, &profile, request),
                    NativeCli::Codex => {
                        let home = profiles.resolve(cli).map(|(_, home)| home.as_path());
                        CodexCatalog::decode(&bytes, &profile, request, home)
                    }
                });
            let status = match answer {
                Ok(mut items) => {
                    let scanned = tokio::task::spawn_blocking(move || {
                        if let Some((_, home)) = profiles.resolve(cli) {
                            let mut children = Vec::new();
                            for item in &mut items {
                                children.extend(item.inspect(home, cli));
                                item.location = None;
                            }
                            items.extend(children);
                        }
                        items
                    })
                    .await;
                    let Ok(mut items) = scanned else {
                        return (None, NativeStatus::Unavailable);
                    };
                    items.sort_by_cached_key(|i| (i.name.to_lowercase(), i.key.clone()));
                    let id = uuid::Uuid::new_v4().simple().to_string();
                    slot.snapshot = Some(Arc::new(Snapshot { id, items }));
                    NativeStatus::Ready
                }
                Err(status) => status,
            };
            slot.last = Some((Instant::now(), status));
            (slot.snapshot.clone(), status)
        })
        .await
        .unwrap_or((None, NativeStatus::Unavailable))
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
        let market = filter.marketplace;
        let order = filter.order.unwrap_or_default();
        let (request, kind) = match filter.tab {
            NativeTab::Marketplace => (NativeRequest::Marketplace, NativeKind::Plugin),
            NativeTab::Installed => (NativeRequest::Installed, NativeKind::Plugin),
            NativeTab::Skills => (NativeRequest::Installed, NativeKind::Skill),
            NativeTab::Mcp => (NativeRequest::Installed, NativeKind::Mcp),
        };
        let (data, status) = self
            .native
            .read(cli, request, filter.refresh.unwrap_or(false))
            .await;
        let profile_id = self.native.profiles.id(cli);
        let snapshot = data.as_ref().map(|d| d.id.clone()).unwrap_or_default();
        let token = |n: usize| {
            format!(
                "{}-{}",
                n,
                hash(&(
                    cli,
                    &profile_id,
                    &snapshot,
                    filter.tab,
                    &q,
                    &market,
                    order,
                    n
                ))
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
        let mut marketplaces: Vec<NativeMarketplace> = Vec::new();
        for item in data.iter().flat_map(|s| s.items.iter()) {
            let source = NativeSource::of(cli, &item.marketplace);
            if item.kind != NativeKind::Plugin || source == NativeSource::Builtin {
                continue;
            }
            let row = match marketplaces.iter().position(|m| m.name == item.marketplace) {
                Some(at) => &mut marketplaces[at],
                None => {
                    marketplaces.push(NativeMarketplace {
                        name: item.marketplace.clone(),
                        source,
                        available: 0,
                        installed: 0,
                    });
                    marketplaces.last_mut().expect("just pushed")
                }
            };
            row.available += 1;
            row.installed += usize::from(item.installed);
        }
        marketplaces.sort_by(|a, b| (a.source, &a.name).cmp(&(b.source, &b.name)));
        // A search's relevance: exact name, name prefix, name contains, description only.
        let relevance = |i: &NativeItem| {
            let name = i.name.to_lowercase();
            if q.is_empty() || name == q {
                Some(0)
            } else if name.starts_with(&q) {
                Some(1)
            } else if name.contains(&q) {
                Some(2)
            } else {
                i.description.to_lowercase().contains(&q).then_some(3)
            }
        };
        let mut matched: Vec<_> = data
            .iter()
            .flat_map(|s| s.items.iter())
            .filter(|i| i.kind == kind)
            .filter(|i| market.as_ref().is_none_or(|m| *m == i.marketplace))
            .filter_map(|i| relevance(i).map(|rank| (rank, i)))
            .collect();
        if order == NativeOrder::Installs {
            // Stable: equal counts keep the snapshot's name order.
            matched.sort_by_key(|(_, i)| std::cmp::Reverse(i.install_count));
        }
        // Stable: within a relevance rank the publisher section leads, then the
        // chosen order, so an exact name from the official marketplace comes first.
        matched.sort_by_key(|(rank, i)| (*rank, NativeSource::of(cli, &i.marketplace)));
        let matched = matched.into_iter().map(|(_, i)| i);
        let mut items: Vec<_> = matched.skip(offset).take(limit + 1).cloned().collect();
        let next = (items.len() > limit).then(|| token(offset + limit));
        items.truncate(limit);
        let profile_label = cli.label();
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
            marketplaces,
            next,
            featured_key: None,
            stale: data.is_some() && status != NativeStatus::Ready,
            status,
            reason,
        })
    }
}
