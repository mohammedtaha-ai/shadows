//! One job: where an agent writes, as the person set it: the mode of each scope, the
//! permissions to write in their own folder, and each project's policy and copied files.
//!
//! The closest setting wins. Whatever cannot be read, or has no permission or policy to stand
//! on, counts as Isolated and says why.
use core_db::{CommandContext, Storage, newtype_id};
use core_projects::ProjectId;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::WorkspacesError;
use crate::model::WorkOwner;
use crate::paths::{Met, Patterns, below};
use crate::policy::{Facts, Judgment, Policy, PolicyRule, SavedPolicy};
use crate::{Workspaces, store};

newtype_id! {
    /// One permission to write in the person's own folder.
    GrantId
}

impl GrantId {
    /// Reconstructs this owner's identifier from a retained database reference.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

/// Where an agent's files go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = WorkMode)]
pub enum Mode {
    /// Into the work's own folder; the person accepts the result.
    Isolated,
    /// Into the work's own folder; the person's policy may accept it for them.
    Autonomous,
    /// Into the person's folder, by a permission for this one work.
    Direct,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Isolated => "isolated",
            Self::Autonomous => "autonomous",
            Self::Direct => "direct",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [Self::Isolated, Self::Autonomous, Self::Direct]
            .into_iter()
            .find(|mode| mode.as_str() == text)
    }
}

/// What an agent does in a project, for a setting that holds for every agent that does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    /// It carries out the tasks of approved plans.
    Executor,
}

impl AgentRole {
    /// Every role whose setting counts.
    const ALL: &[Self] = &[Self::Executor];

    fn as_str(self) -> &'static str {
        match self {
            Self::Executor => "executor",
        }
    }
}

/// What a mode is set for, the widest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum ModeScope {
    Default,
    Project {
        project_id: ProjectId,
    },
    Role {
        project_id: ProjectId,
        role: AgentRole,
    },
    Work {
        project_id: ProjectId,
        owner: WorkOwner,
    },
}

/// Which scope a mode came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = WorkModeSource)]
pub enum SetFor {
    Default,
    Project,
    Role,
    Work,
}

/// Why the mode is stricter than the one that was set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = WorkModeStricter)]
pub enum Stricter {
    /// The saved setting cannot be read by this version.
    UnreadableSetting,
    /// Direct has no permission for this work, or its permission has ended.
    NoPermission,
    /// Autonomous has no policy that could allow anything.
    Policy { rule: PolicyRule },
}

/// The mode a work starts in now. A work that runs keeps the one it started in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = EffectiveWorkMode)]
pub struct Effective {
    pub mode: Mode,
    pub from: SetFor,
    #[schema(required)]
    pub stricter_because: Option<Stricter>,
    /// The permission Direct stands on.
    #[schema(required)]
    pub grant: Option<DirectGrant>,
}

/// The mode of one role in a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = RoleWorkMode)]
pub struct RoleMode {
    pub role: AgentRole,
    /// The role's own setting; none follows the project.
    #[schema(required)]
    pub set: Option<Mode>,
    pub in_force: Effective,
}

/// Where a project's agents write, and everything the person set about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct WorkModes {
    pub in_force: Effective,
    /// The project's own setting; none follows the default.
    #[schema(required)]
    pub set: Option<Mode>,
    /// Every role whose setting counts, set or not.
    pub roles: Vec<RoleMode>,
    pub policy: SavedPolicy,
    /// The ignored files a new workspace gets a copy of.
    pub copies: Vec<String>,
    /// The permissions to write in the person's folder that hold now, oldest first.
    pub direct: Vec<DirectGrant>,
}

/// The person's permission for one agent to write in their own folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct DirectGrant {
    pub id: GrantId,
    pub project_id: ProjectId,
    /// The one task or conversation it is for. Nothing inherits it.
    pub owner: WorkOwner,
    /// The agent, as the person saw it named.
    pub agent: String,
    /// Patterns from the project's folder: `*` stops at `/`, `**` crosses it.
    pub paths: Vec<String>,
    /// When it ends by itself; none when it ends with the work.
    #[schema(required)]
    pub ends_at: Option<String>,
    pub granted_at: String,
    #[schema(required)]
    pub ended_at: Option<String>,
}

impl DirectGrant {
    /// Whether the agent may write `path`, relative to the project's folder.
    pub fn admits(&self, path: &str) -> bool {
        Patterns::from_top(&self.paths).is_ok_and(|p| matches!(p.meet(path), Met::By(_)))
    }

    /// Whether it was given to the agent that goes by one of `names`.
    pub fn is_for(&self, names: &[&str]) -> bool {
        names.contains(&self.agent.as_str())
    }

    pub(crate) fn live(&self) -> bool {
        let over = |at: &String| match (Storage::instant(at), Storage::instant(&Storage::now())) {
            (Ok(end), Ok(now)) => end <= now,
            _ => true,
        };
        self.ended_at.is_none() && !self.ends_at.as_ref().is_some_and(over)
    }
}

/// What the person allows in the dialog that grants Direct.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DirectRequest {
    pub project_id: ProjectId,
    pub owner: WorkOwner,
    pub agent: String,
    pub paths: Vec<String>,
    /// RFC 3339; none ends it with the work.
    #[schema(required)]
    pub ends_at: Option<String>,
}

impl ModeScope {
    /// The row that holds it: its kind, project and key.
    pub(crate) fn row(&self) -> (&'static str, String, String) {
        match self {
            Self::Default => ("default", String::new(), String::new()),
            Self::Project { project_id } => ("project", project_id.to_string(), String::new()),
            Self::Role { project_id, role } => {
                ("role", project_id.to_string(), role.as_str().to_string())
            }
            Self::Work { project_id, owner } => {
                let key = format!("{}:{}", owner.kind(), owner.key());
                ("work", project_id.to_string(), key)
            }
        }
    }
}

impl Workspaces {
    /// Everything the person set for a project's works, and the modes that come of it.
    pub async fn modes(&self, project: &ProjectId) -> Result<WorkModes, WorkspacesError> {
        self.inner.projects.get(project).await?;
        let mut roles = Vec::new();
        for role in AgentRole::ALL.iter().copied() {
            let project_id = project.clone();
            roles.push(RoleMode {
                role,
                set: self.set_for(ModeScope::Role { project_id, role }).await?,
                in_force: self.mode_for(project, Some(role), None).await?,
            });
        }
        let project_id = project.clone();
        Ok(WorkModes {
            in_force: self.mode_for(project, None, None).await?,
            set: self.set_for(ModeScope::Project { project_id }).await?,
            roles,
            policy: self.policy(project).await?,
            copies: self.carry(project).await?,
            direct: self.grants(project).await?,
        })
    }

    /// The scope's own setting; one that cannot be read is none, as `mode_for` says why.
    async fn set_for(&self, scope: ModeScope) -> Result<Option<Mode>, WorkspacesError> {
        let text = self.inner.store.mode(&scope).await?;
        Ok(text.and_then(|text| Mode::parse(&text)))
    }

    /// The mode a work starts in now, and where that comes from. A work is given by its owner
    /// and the names its agent goes by: a permission of the person counts for that agent only.
    pub async fn mode_for(
        &self,
        project: &ProjectId,
        role: Option<AgentRole>,
        work: Option<(&WorkOwner, &[&str])>,
    ) -> Result<Effective, WorkspacesError> {
        let owner = work.map(|(owner, _)| owner);
        let store = &self.inner.store;
        let mut scopes = Vec::new();
        let project_id = project.clone();
        if let Some(owner) = owner.cloned() {
            let project_id = project_id.clone();
            scopes.push((SetFor::Work, ModeScope::Work { project_id, owner }));
        }
        if let Some(role) = role {
            let project_id = project_id.clone();
            scopes.push((SetFor::Role, ModeScope::Role { project_id, role }));
        }
        scopes.push((SetFor::Project, ModeScope::Project { project_id }));
        scopes.push((SetFor::Default, ModeScope::Default));
        let mut effective = Effective {
            mode: Mode::Isolated,
            from: SetFor::Default,
            stricter_because: None,
            grant: None,
        };
        for (from, scope) in scopes {
            let Some(text) = store.mode(&scope).await? else {
                continue;
            };
            effective.from = from;
            match Mode::parse(&text) {
                Some(mode) => effective.mode = mode,
                None => effective.stricter_because = Some(Stricter::UnreadableSetting),
            }
            break;
        }
        match effective.mode {
            Mode::Isolated => {}
            Mode::Autonomous => {
                if let Some(rule) = self.policy(project).await?.unusable() {
                    effective.mode = Mode::Isolated;
                    effective.stricter_because = Some(Stricter::Policy { rule });
                }
            }
            Mode::Direct => {
                effective.grant = match work {
                    Some((owner, agent)) => (store.grants_of(project, owner).await?.into_iter())
                        .find(|grant| grant.live() && grant.is_for(agent)),
                    None => None,
                };
                if effective.grant.is_none() {
                    effective.mode = Mode::Isolated;
                    effective.stricter_because = Some(Stricter::NoPermission);
                }
            }
        }
        Ok(effective)
    }

    /// Sets the mode of a scope, or clears it so the next wider one counts. Direct is never set
    /// here: `grant_direct` gives it to one work, with its permission.
    pub async fn set_mode(
        &self,
        command: String,
        scope: ModeScope,
        mode: Option<Mode>,
    ) -> Result<(), WorkspacesError> {
        if mode == Some(Mode::Direct) {
            return Err(WorkspacesError::DirectIsPerWork);
        }
        let params = serde_json::json!({ "scope": scope, "mode": mode });
        let ctx = CommandContext::user(command, "workspace.set_mode", params);
        self.inner.store.set_mode(&ctx, &scope, mode).await
    }

    /// The person lets one agent write in their own folder, in one task or conversation. The
    /// work's mode becomes Direct with it.
    pub async fn grant_direct(
        &self,
        command: String,
        request: DirectRequest,
    ) -> Result<DirectGrant, WorkspacesError> {
        let refused = WorkspacesError::Invalid;
        let mut request = request;
        if request.agent.trim().is_empty() {
            return Err(refused("name the agent the permission is for".into()));
        }
        if request.paths.is_empty() {
            return Err(refused("name the paths the agent may write".into()));
        }
        for path in &mut request.paths {
            *path = below(path).map_err(refused)?;
        }
        Patterns::from_top(&request.paths).map_err(refused)?;
        if let Some(at) = &request.ends_at {
            Storage::instant(at).map_err(|_| refused(format!("`{at}` is not a time")))?;
        }
        let params = serde_json::json!({ "request": request });
        let ctx = CommandContext::user(command, "workspace.grant_direct", params);
        self.inner.store.grant(&ctx, request).await
    }

    /// Ends a permission now. An agent that is working under it must be stopped by the caller,
    /// which the answer names.
    pub async fn withdraw(
        &self,
        command: String,
        id: &GrantId,
    ) -> Result<DirectGrant, WorkspacesError> {
        let params = serde_json::json!({ "grant": id });
        let ctx = CommandContext::user(command, "workspace.withdraw", params);
        self.inner.store.withdraw(&ctx, id).await
    }

    /// The permissions that hold now in a project, oldest first.
    pub async fn grants(&self, project: &ProjectId) -> Result<Vec<DirectGrant>, WorkspacesError> {
        let mut grants = self.inner.store.grants(project).await?;
        grants.retain(DirectGrant::live);
        Ok(grants)
    }

    /// The work is over: every permission for it ends, whatever time was left.
    pub async fn work_ended(&self, owner: &WorkOwner) -> Result<(), WorkspacesError> {
        self.inner.store.end_grants(owner).await
    }

    pub async fn policy(&self, project: &ProjectId) -> Result<SavedPolicy, WorkspacesError> {
        Ok(match self.inner.store.policy(project).await? {
            None => SavedPolicy::None,
            Some(text) => {
                let policy = serde_json::from_str::<Policy>(&text).ok();
                match policy.and_then(|policy| policy.validated().ok()) {
                    Some(policy) => SavedPolicy::Set { policy },
                    None => SavedPolicy::Unreadable,
                }
            }
        })
    }

    pub async fn set_policy(
        &self,
        command: String,
        project: &ProjectId,
        policy: Option<Policy>,
    ) -> Result<(), WorkspacesError> {
        let policy = policy.map(Policy::validated).transpose();
        let policy = policy.map_err(WorkspacesError::Invalid)?;
        let params = serde_json::json!({ "project": project, "policy": policy });
        let ctx = CommandContext::user(command, "workspace.set_policy", params);
        let text = policy.map(|p| serde_json::to_string(&p)).transpose()?;
        let column = store::ProjectColumn::Policy;
        self.inner
            .store
            .set_project(&ctx, project, column, text)
            .await
    }

    /// Whether a result may enter the person's branch by the project's policy as it is now.
    pub async fn judge(
        &self,
        project: &ProjectId,
        facts: &Facts,
    ) -> Result<Judgment, WorkspacesError> {
        Ok(self.policy(project).await?.judge(facts))
    }

    /// The ignored files, such as `.env`, a new workspace of the project gets a copy of.
    pub async fn carry(&self, project: &ProjectId) -> Result<Vec<String>, WorkspacesError> {
        let text = self.inner.store.carry(project).await?;
        Ok(text
            .map(|text| serde_json::from_str(&text))
            .transpose()?
            .unwrap_or_default())
    }

    pub async fn set_carry(
        &self,
        command: String,
        project: &ProjectId,
        paths: Vec<String>,
    ) -> Result<(), WorkspacesError> {
        let mut kept = Vec::new();
        for path in &paths {
            let path = below(path).map_err(WorkspacesError::Invalid)?;
            if path
                .split('/')
                .any(|part| part.eq_ignore_ascii_case(".git"))
            {
                let why = "a repository's own `.git` is never copied".to_string();
                return Err(WorkspacesError::Invalid(why));
            }
            kept.push(path);
        }
        kept.sort();
        kept.dedup();
        let params = serde_json::json!({ "project": project, "paths": kept });
        let ctx = CommandContext::user(command, "workspace.set_carry", params);
        let text = Some(serde_json::to_string(&kept)?);
        let column = store::ProjectColumn::Carry;
        self.inner
            .store
            .set_project(&ctx, project, column, text)
            .await
    }
}
