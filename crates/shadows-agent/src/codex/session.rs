//! Opening a Planner thread and reading its native model choices.
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Connection, GRANT_ENV, planner_server};
use crate::TurnSettings;
use crate::choices::{Choice, Offered, OptionIds};
use crate::connection::{ConnectionError, McpServerSpec, Opened, SessionSetup, SessionStart};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Effort {
    reasoning_effort: String,
    description: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    model: String,
    display_name: String,
    description: String,
    default_reasoning_effort: String,
    supported_reasoning_efforts: Vec<Effort>,
}

impl Model {
    fn choice(&self) -> Choice {
        choice(
            &self.model,
            &self.display_name,
            Some(self.description.clone()),
        )
    }

    fn efforts(&self) -> Vec<Choice> {
        self.supported_reasoning_efforts
            .iter()
            .map(|effort| {
                choice(
                    &effort.reasoning_effort,
                    &effort.reasoning_effort,
                    Some(effort.description.clone()),
                )
            })
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelPage {
    data: Vec<Model>,
    next_cursor: Option<String>,
}

pub(super) struct Selection {
    thread: String,
    catalog: Vec<Model>,
    current: TurnSettings,
}

impl Selection {
    fn model(&self, id: &str) -> Option<&Model> {
        self.catalog.iter().find(|m| m.model == id)
    }

    fn offered(&self) -> Result<Offered, ConnectionError> {
        let current = self
            .model(&self.current.model)
            .ok_or(ConnectionError::Protocol(
                "Codex selected a model outside its catalog",
            ))?;
        Ok(Offered {
            models: self.catalog.iter().map(Model::choice).collect(),
            efforts: current.efforts(),
            modes: crate::policy::modes(crate::policy::CODEX)
                .iter()
                .map(|m| choice(m.id, m.label, Some(m.description.into())))
                .collect(),
            current: self.current.clone(),
            ids: OptionIds {
                model: "model".into(),
                effort: Some("effort".into()),
                mode: "mode".into(),
            },
        })
    }
}

/// The permission profile `ask` selects; `catalog_spec` defines its filesystem.
pub(super) const ASK_PROFILE: &str = "shadows_ask";

/// Where one Codex mode's filesystem comes from. A legacy sandbox and a named
/// profile replace each other in Codex, so a mode sends exactly one.
enum Sandbox {
    /// A legacy sandbox mode, as requested and as Codex reports it.
    Legacy {
        mode: &'static str,
        kind: &'static str,
    },
    /// A named permission profile, which Codex reports as its active profile.
    Profile(&'static str),
}

/// What one Codex mode asks of Codex: its sandbox, the approval policy, and who
/// reviews a request. Read only asks nothing; Approve for me writes inside the
/// project and its `.git` (its profile), and Codex's reviewer allows or denies
/// each request itself, so none is held for the person.
pub(super) struct Policy {
    sandbox: Sandbox,
    pub(super) approval: &'static str,
    pub(super) reviewer: &'static str,
}

impl Policy {
    pub(super) fn of(mode: &str) -> Option<Self> {
        match mode {
            crate::policy::CODEX_READ_ONLY => Some(Self {
                sandbox: Sandbox::Legacy {
                    mode: "read-only",
                    kind: "readOnly",
                },
                approval: "never",
                reviewer: "user",
            }),
            crate::policy::CODEX_ASK => Some(Self {
                sandbox: Sandbox::Profile(ASK_PROFILE),
                approval: "on-request",
                reviewer: "auto_review",
            }),
            _ => None,
        }
    }

    /// The opening's request: the thread's sandbox, approval and reviewer.
    fn thread_params(&self) -> Value {
        let mut params = json!({
            "approvalPolicy": self.approval,
            "approvalsReviewer": self.reviewer,
        });
        match self.sandbox {
            Sandbox::Legacy { mode, .. } => params["sandbox"] = json!(mode),
            Sandbox::Profile(id) => params["permissions"] = json!(id),
        }
        params
    }

    /// The per-turn override, which moves an open thread to this mode.
    pub(super) fn turn_params(&self) -> Value {
        let mut params = json!({
            "approvalPolicy": self.approval,
            "approvalsReviewer": self.reviewer,
        });
        match self.sandbox {
            Sandbox::Legacy { kind, .. } => params["sandboxPolicy"] = json!({"type": kind}),
            Sandbox::Profile(id) => params["permissions"] = json!(id),
        }
        params
    }

    /// Whether an opened thread runs under this mode, as Codex echoes it.
    fn echoed(&self, opened: &Value) -> bool {
        let sandbox = match self.sandbox {
            Sandbox::Legacy { kind, .. } => {
                opened.pointer("/sandbox/type").and_then(Value::as_str) == Some(kind)
            }
            Sandbox::Profile(id) => {
                opened
                    .pointer("/activePermissionProfile/id")
                    .and_then(Value::as_str)
                    == Some(id)
            }
        };
        sandbox
            && opened["approvalPolicy"].as_str() == Some(self.approval)
            && opened["approvalsReviewer"].as_str() == Some(self.reviewer)
    }
}

fn choice(id: &str, label: &str, description: Option<String>) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
        description,
        enabled: true,
        reason: None,
    }
}

impl Connection {
    pub async fn start_session(
        &self,
        cwd: &Path,
        how: SessionStart,
        setup: &SessionSetup,
        permitted_tools: &[&str],
    ) -> Result<Opened, ConnectionError> {
        let (url, _) = planner_server(setup)?;
        let preflight: Value = self
            .rpc
            .request(
                "config/read",
                json!({
                    "cwd": cwd, "includeLayers": false
                }),
            )
            .await?;
        match preflight.pointer("/config/mcp_servers") {
            // The person's own servers in their Codex home, when the session keeps them.
            Some(Value::Object(_)) if setup.full => {}
            Some(Value::Object(servers)) if servers.is_empty() => {}
            None if preflight["config"].is_object() => {}
            _ => {
                return Err(ConnectionError::Rpc(
                    "The dedicated Codex home contains unexpected MCP configuration".into(),
                ));
            }
        }
        self.require_account().await?;
        let approvals: serde_json::Map<String, Value> = permitted_tools
            .iter()
            .filter(|name| !name.ends_with("_approve"))
            .map(|name| (name.to_string(), json!({"approval_mode":"approve"})))
            .collect();
        // A thread opens in the default mode; the person's mode, set after
        // opening, reaches Codex on every turn (`Policy::turn_params`).
        let mode = crate::policy::default_mode(crate::policy::CODEX)
            .ok_or(ConnectionError::Protocol("Codex has no default mode"))?;
        let policy = Policy::of(mode).ok_or(ConnectionError::Protocol("unknown Codex mode"))?;
        let mut params = json!({
            "cwd": cwd,
            "developerInstructions": setup.append,
            "config": {
                "mcp_servers.shadows": {
                    "url": url, "required": true, "enabled_tools": permitted_tools,
                    "bearer_token_env_var": GRANT_ENV,
                    "default_tools_approval_mode": "prompt",
                    "tools": approvals,
                }
            }
        });
        let mut designer_servers = std::collections::BTreeSet::new();
        if setup.codex_designer || setup.full || !setup.optional_servers.is_empty() {
            for server in setup.mcp.iter().skip(1) {
                let (name, mut config) = match server {
                    McpServerSpec::Http { name, url, headers } => {
                        let headers: std::collections::BTreeMap<_, _> = headers
                            .iter()
                            .map(|(name, value)| (name.as_str(), value.as_str()))
                            .collect();
                        (
                            name,
                            json!({"url": url, "http_headers": headers, "required": true}),
                        )
                    }
                    McpServerSpec::Stdio {
                        name,
                        command,
                        args,
                        env,
                    } => {
                        let env: std::collections::BTreeMap<_, _> = env
                            .iter()
                            .map(|(name, value)| (name.as_str(), value.as_str()))
                            .collect();
                        (
                            name,
                            json!({"command": command, "args": args, "env": env, "required": true}),
                        )
                    }
                };
                let twice = params["config"]
                    .get(format!("mcp_servers.{name}"))
                    .is_some();
                if name == "shadows" || twice {
                    return Err(ConnectionError::Protocol("duplicate designer MCP server"));
                }
                if setup.optional_servers.contains(name) {
                    config["required"] = json!(false);
                    let approved = format!("mcp__{name}__*");
                    if setup.allowed_tools.contains(&approved) {
                        config["default_tools_approval_mode"] = json!("approve");
                    }
                } else {
                    designer_servers.insert(name.as_str());
                }
                params["config"][format!("mcp_servers.{name}")] = config;
            }
        }
        if let (Value::Object(params), Value::Object(mode)) = (&mut params, policy.thread_params())
        {
            params.extend(mode);
        }
        let method = match &how {
            SessionStart::New => "thread/start",
            SessionStart::Resume(id) => {
                params["threadId"] = json!(id);
                params["excludeTurns"] = json!(true);
                "thread/resume"
            }
            // The source's history is copied into a new native thread; the
            // source itself is never resumed or written by the fork.
            SessionStart::Fork(source) => {
                params["threadId"] = json!(source);
                params["excludeTurns"] = json!(true);
                "thread/fork"
            }
        };
        let opened: Value = self.rpc.request(method, params).await.map_err(|error| {
            if designer_servers.is_empty() {
                error
            } else {
                ConnectionError::Protocol("Codex could not open the configured designer session")
            }
        })?;
        let thread = opened.pointer("/thread/id").and_then(Value::as_str).ok_or(
            ConnectionError::Protocol("Codex did not return a thread ID"),
        )?;
        match &how {
            SessionStart::Resume(expected) if expected != thread => {
                return Err(ConnectionError::Protocol(
                    "Codex resumed a different thread",
                ));
            }
            SessionStart::Fork(source) if source == thread => {
                return Err(ConnectionError::Protocol(
                    "Codex answered a fork with its source thread",
                ));
            }
            _ => {}
        }
        // Account windows are a display fact read from the provider, which
        // takes seconds: the opening neither waits for them nor fails without.
        let (rpc, prompts) = (self.rpc.clone(), self.prompts.clone());
        tokio::spawn(async move {
            if let Ok(limits) = rpc
                .request::<Value>("account/rateLimits/read", Value::Null)
                .await
            {
                prompts.first_limits(&limits["rateLimits"]);
            }
        });
        if !policy.echoed(&opened) {
            return Err(ConnectionError::Protocol(
                "Codex did not accept the Planner sandbox policy",
            ));
        }
        self.verify_tools(thread, permitted_tools, designer_servers, setup)
            .await?;
        let catalog = self.catalog().await?;
        let model = opened["model"].as_str().ok_or(ConnectionError::Protocol(
            "Codex did not report its selected model",
        ))?;
        // A thread opened without an effort runs at its model's default.
        let effort = opened["reasoningEffort"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| {
                catalog
                    .iter()
                    .find(|entry| entry.model == model)
                    .map(|entry| entry.default_reasoning_effort.clone())
            });
        let selection = Selection {
            thread: thread.into(),
            catalog,
            current: TurnSettings {
                model: model.into(),
                mode: mode.into(),
                effort,
            },
        };
        let options = selection.offered()?;
        *self.selection.lock().unwrap() = Some(selection);
        Ok(Opened {
            session_id: thread.into(),
            options,
        })
    }

    async fn verify_tools(
        &self,
        thread: &str,
        permitted: &[&str],
        mut designer_servers: std::collections::BTreeSet<&str>,
        setup: &SessionSetup,
    ) -> Result<(), ConnectionError> {
        let inventory: Value = self
            .rpc
            .request(
                "mcpServerStatus/list",
                json!({
                    "threadId": thread, "detail": "full"
                }),
            )
            .await?;
        let statuses = inventory["data"]
            .as_array()
            .ok_or(ConnectionError::Protocol(
                "Codex did not return its MCP inventory",
            ))?;
        if !inventory["nextCursor"].is_null() {
            return Err(ConnectionError::Protocol(
                "Codex returned unexpected MCP inventory pages",
            ));
        }
        let mut shadows = false;
        for server in statuses {
            let tools = server["tools"]
                .as_object()
                .ok_or(ConnectionError::Protocol(
                    "Codex returned an invalid MCP tool list",
                ))?;
            let empty = |name: &str| server[name].as_array().is_some_and(Vec::is_empty);
            if server["name"]
                .as_str()
                .is_some_and(|name| designer_servers.remove(name))
            {
                continue;
            }
            // An add-on, or in a full session a server the person has in their Codex home.
            if server["name"].as_str().is_some_and(|name| {
                name != "shadows"
                    && (setup.full || setup.optional_servers.iter().any(|n| n == name))
            }) {
                continue;
            }
            if !empty("resources") || !empty("resourceTemplates") {
                return Err(ConnectionError::Protocol(
                    "Codex exposed unexpected MCP resources",
                ));
            }
            match server["name"].as_str() {
                Some("shadows")
                    if !shadows
                        && tools.len() == permitted.len()
                        && permitted.iter().all(|name| tools.contains_key(*name)) =>
                {
                    shadows = true
                }
                _ => {
                    return Err(ConnectionError::Protocol(
                        "Codex exposed unexpected MCP tools",
                    ));
                }
            }
        }
        if !designer_servers.is_empty() {
            return Err(ConnectionError::Protocol(
                "Codex did not initialize every configured designer MCP server",
            ));
        }
        if !shadows {
            return Err(ConnectionError::Protocol(
                "Codex did not initialize the required Shadows server",
            ));
        }
        Ok(())
    }

    async fn read_account(&self) -> Result<Value, ConnectionError> {
        self.rpc
            .request("account/read", json!({"refreshToken": false}))
            .await
    }

    /// `None` when it did not answer.
    pub async fn account(&self) -> Option<crate::CliAccount> {
        let answer = self.read_account().await.ok()?;
        Some(crate::CliAccount::from_codex_account(&answer))
    }

    async fn require_account(&self) -> Result<(), ConnectionError> {
        let answer = self.read_account().await?;
        if crate::CliAccount::from_codex_account(&answer).stored != Some(true) {
            return Err(ConnectionError::Rpc(crate::SignedOut::reason(
                "Sign in to Codex in the dedicated Shadows home",
            )));
        }
        Ok(())
    }

    /// The native model list already provides the efforts of every model.
    pub async fn model_choices(&self) -> Result<Vec<(Choice, Vec<Choice>)>, ConnectionError> {
        self.require_account().await?;
        Ok(self
            .catalog()
            .await?
            .iter()
            .map(|model| (model.choice(), model.efforts()))
            .collect())
    }

    async fn catalog(&self) -> Result<Vec<Model>, ConnectionError> {
        let mut cursor = None;
        let mut catalog = Vec::new();
        let mut seen = std::collections::HashSet::new();
        loop {
            let page: ModelPage = self
                .rpc
                .request(
                    "model/list",
                    json!({
                        "cursor": cursor, "includeHidden": false
                    }),
                )
                .await?;
            catalog.extend(page.data);
            let Some(next) = page.next_cursor else {
                return Ok(catalog);
            };
            if !seen.insert(next.clone()) {
                return Err(ConnectionError::Protocol(
                    "Codex repeated a model catalog page",
                ));
            }
            cursor = Some(next);
        }
    }

    pub fn set_option(
        &self,
        thread: &str,
        id: &str,
        value: &str,
    ) -> Result<Offered, ConnectionError> {
        let mut selection = self.selection.lock().unwrap();
        let selection = selection
            .as_mut()
            .filter(|s| s.thread == thread)
            .ok_or(ConnectionError::Closed)?;
        let unavailable = || ConnectionError::Rpc("Codex setting is not offered".into());
        match id {
            "model" => {
                let model = selection.model(value).ok_or_else(unavailable)?;
                let effort = model
                    .supported_reasoning_efforts
                    .iter()
                    .find(|e| e.reasoning_effort == model.default_reasoning_effort)
                    .map(|e| e.reasoning_effort.clone());
                selection.current.model = value.into();
                selection.current.effort = effort;
            }
            "effort" => {
                let model = selection
                    .model(&selection.current.model)
                    .ok_or_else(unavailable)?;
                if !model
                    .supported_reasoning_efforts
                    .iter()
                    .any(|e| e.reasoning_effort == value)
                {
                    return Err(unavailable());
                }
                selection.current.effort = Some(value.into());
            }
            "mode" if Policy::of(value).is_some() => selection.current.mode = value.into(),
            _ => return Err(unavailable()),
        }
        selection.offered()
    }

    pub(super) fn settings(&self, thread: &str) -> Result<TurnSettings, ConnectionError> {
        self.selection
            .lock()
            .unwrap()
            .as_ref()
            .filter(|s| s.thread == thread)
            .map(|s| s.current.clone())
            .ok_or(ConnectionError::Closed)
    }
}
