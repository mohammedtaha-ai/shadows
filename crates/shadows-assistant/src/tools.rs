//! One job: the tools of a session: the MCP servers it was opened with, and its skills.
use crate::prompt::Skill;
use agent_client_protocol::v1::schema::{McpServer, ToolKind};
use anthropic::types::beta::messages::{BetaTool, BetaToolInputSchema, BetaToolUnion};
use rmcp::RoleClient;
use rmcp::ServiceExt;
use rmcp::model::{
    CallToolRequestParams, ContentBlock as McpContent, Tool as McpTool, ToolAnnotations,
};
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

/// Shadows' own server, whose tools the person never has to allow: they read, and the grant
/// behind them is what holds them to it.
const OURS: &str = "shadows";
const SKILL: &str = "skill";
/// How long a server may take to start. `npx` downloads one the first time it runs.
const START: Duration = Duration::from_secs(60);
/// How much of one result the model is given.
const RESULT: usize = 60_000;

struct Server {
    name: String,
    running: RunningService<RoleClient, ()>,
    /// Ends the server's process with the session.
    _process: Option<shadows_process::ProcessHandle>,
}

struct Held {
    server: usize,
    tool: McpTool,
}

pub(crate) struct Toolbox {
    servers: Vec<Server>,
    tools: HashMap<String, Held>,
    /// The names in the order the model is told of them, which must not change in a session.
    order: Vec<String>,
    skills: Vec<Skill>,
    allowed: HashSet<String>,
    denied: HashSet<String>,
    /// Servers that did not start, each with why.
    pub(crate) failed: Vec<String>,
}

/// Whether the person is asked before a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Leave {
    Run,
    Ask,
    Refuse,
}

pub(crate) struct Answer {
    pub(crate) text: String,
    pub(crate) images: Vec<(String, String)>,
    pub(crate) failed: bool,
}

impl Answer {
    pub(crate) fn failed(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            images: vec![],
            failed: true,
        }
    }
}

impl Toolbox {
    /// Starts every server beside the others. One that fails is left out and named: a server
    /// of the person's that is broken must not cost them the conversation.
    pub(crate) async fn open(
        servers: &[McpServer],
        home: &Path,
        allowed: Vec<String>,
        skills: Vec<Skill>,
    ) -> Self {
        let started = futures_util::future::join_all(servers.iter().map(|server| async move {
            let name = match server {
                McpServer::Http(server) => server.name.clone(),
                McpServer::Stdio(server) => server.name.clone(),
                _ => "unknown".into(),
            };
            let opened = tokio::time::timeout(START, start(server, home)).await;
            let opened = opened.unwrap_or_else(|_| Err("it did not start in a minute".into()));
            (name, opened)
        }))
        .await;
        let rules = rules(home);
        let mut held = Self {
            servers: vec![],
            tools: HashMap::new(),
            order: vec![],
            skills,
            allowed: allowed.into_iter().chain(rules.0).collect(),
            denied: rules.1,
            failed: vec![],
        };
        for (name, opened) in started {
            match opened {
                Ok((running, process, tools)) => {
                    let at = held.servers.len();
                    for tool in tools {
                        let id = tool_id(&name, &tool.name);
                        if held.denied.contains(&id) || held.tools.contains_key(&id) {
                            continue;
                        }
                        held.order.push(id.clone());
                        held.tools.insert(id, Held { server: at, tool });
                    }
                    held.servers.push(Server {
                        name,
                        running,
                        _process: process,
                    });
                }
                Err(reason) => {
                    tracing::warn!(server = %name, %reason, "assistant.server_failed");
                    held.failed.push(format!("{name}: {reason}"));
                }
            }
        }
        held.order.sort();
        held
    }

    /// As the model is told of them.
    pub(crate) fn offered(&self) -> Vec<BetaToolUnion> {
        let mut offered: Vec<BetaToolUnion> = self
            .order
            .iter()
            .filter_map(|id| {
                let tool = &self.tools[id].tool;
                let schema = input_schema(Value::Object((*tool.input_schema).clone()))?;
                let mut told = BetaTool::new(id.clone(), schema);
                if let Some(about) = &tool.description {
                    told = told.description(about.to_string());
                }
                Some(told.into())
            })
            .collect();
        if !self.skills.is_empty()
            && let Some(schema) = input_schema(json!({
                "type": "object",
                "properties": {"name": {"type": "string", "description": "The skill's name"}},
                "required": ["name"]
            }))
        {
            let about = "Read one of your skills before work it covers.";
            offered.push(BetaTool::new(SKILL, schema).description(about).into());
        }
        offered
    }

    /// `unattended` is the person's choice that nothing is asked; a tool that says it destroys
    /// is asked about even then.
    pub(crate) fn leave(&self, id: &str, unattended: bool) -> Leave {
        if id == SKILL {
            return Leave::Run;
        }
        if self.denied.contains(id) {
            return Leave::Refuse;
        }
        let Some(held) = self.tools.get(id) else {
            // `call` says that there is no such tool.
            return Leave::Run;
        };
        let server = &self.servers[held.server].name;
        let allowed = self.allowed.contains(id)
            || self.allowed.contains(&format!("mcp__{server}__*"))
            || self.allowed.contains(&format!("mcp__{server}"));
        leave(server, held.tool.annotations.as_ref(), allowed, unattended)
    }

    /// The words a person reads for a call, and what kind of work it is.
    pub(crate) fn describe(&self, id: &str, input: &Value) -> (String, ToolKind) {
        if id == SKILL {
            let name = input["name"].as_str().unwrap_or_default();
            return (format!("Read the skill {name}"), ToolKind::Read);
        }
        let Some(held) = self.tools.get(id) else {
            return (id.to_owned(), ToolKind::Other);
        };
        let hints = held.tool.annotations.as_ref();
        let title = held
            .tool
            .title
            .clone()
            .or_else(|| hints.and_then(|h| h.title.clone()))
            .unwrap_or_else(|| held.tool.name.replace(['_', '-'], " "));
        let server = &self.servers[held.server].name;
        let reads = server == OURS || hints.and_then(|h| h.read_only_hint) == Some(true);
        let title = if server == OURS {
            title
        } else {
            format!("{server}: {title}")
        };
        (
            title,
            if reads {
                ToolKind::Read
            } else {
                ToolKind::Other
            },
        )
    }

    pub(crate) async fn call(&self, id: &str, input: &Value) -> Answer {
        if id == SKILL {
            let name = input["name"].as_str().unwrap_or_default();
            let found = self.skills.iter().find(|skill| skill.name == name);
            return match found.map(|skill| std::fs::read_to_string(&skill.file)) {
                Some(Ok(text)) => Answer {
                    text: cut(text),
                    images: vec![],
                    failed: false,
                },
                Some(Err(_)) => Answer::failed("This skill can no longer be read."),
                None => Answer::failed(format!("You have no skill named {name}.")),
            };
        }
        let Some(held) = self.tools.get(id) else {
            return Answer::failed(format!("There is no tool named {id}."));
        };
        let params = CallToolRequestParams::new(held.tool.name.to_string())
            .with_arguments(input.as_object().cloned().unwrap_or_default());
        match self.servers[held.server].running.call_tool(params).await {
            Ok(result) => {
                let mut answer = Answer {
                    text: String::new(),
                    images: vec![],
                    failed: result.is_error == Some(true),
                };
                for block in result.content {
                    match block {
                        McpContent::Text(text) => {
                            if !answer.text.is_empty() {
                                answer.text.push('\n');
                            }
                            answer.text.push_str(&text.text);
                        }
                        McpContent::Image(image) => {
                            answer.images.push((image.mime_type, image.data));
                        }
                        _ => {}
                    }
                }
                if answer.text.is_empty()
                    && let Some(value) = result.structured_content
                {
                    answer.text = value.to_string();
                }
                answer.text = cut(answer.text);
                answer
            }
            Err(error) => Answer::failed(format!("The tool could not be called: {error}")),
        }
    }
}

fn leave(server: &str, says: Option<&ToolAnnotations>, allowed: bool, unattended: bool) -> Leave {
    let reads = says.and_then(|says| says.read_only_hint) == Some(true);
    let destroys = !reads && says.and_then(|says| says.destructive_hint) == Some(true);
    if server == OURS || reads || allowed || (unattended && !destroys) {
        Leave::Run
    } else {
        Leave::Ask
    }
}

type Opened = (
    RunningService<RoleClient, ()>,
    Option<shadows_process::ProcessHandle>,
    Vec<McpTool>,
);

async fn start(server: &McpServer, home: &Path) -> Result<Opened, String> {
    let (running, process) = match server {
        McpServer::Http(server) => {
            let mut headers = HashMap::new();
            for header in &server.headers {
                let name = reqwest::header::HeaderName::from_bytes(header.name.as_bytes())
                    .map_err(|_| "a header of it has no usable name")?;
                let mut value = reqwest::header::HeaderValue::from_str(&header.value)
                    .map_err(|_| "a header of it has no usable value")?;
                value.set_sensitive(true);
                headers.insert(name, value);
            }
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|error| error.to_string())?;
            let config = StreamableHttpClientTransportConfig::with_uri(server.url.clone())
                .custom_headers(headers);
            let transport = StreamableHttpClientTransport::with_client(client, config);
            let running = ().serve(transport).await;
            (running.map_err(|_| "it refused the connection")?, None)
        }
        McpServer::Stdio(server) => {
            // What this process was given for its tools, less what is only the engine's.
            let mut env: HashMap<String, String> = std::env::vars()
                .filter(|(name, _)| name != shadows_agent::assistant::LAUNCH_ENV)
                .collect();
            env.extend(server.env.iter().map(|e| (e.name.clone(), e.value.clone())));
            let mut handle = shadows_process::spawn(shadows_process::ProcessSpec {
                executable: server.command.clone(),
                args: server.args.clone(),
                cwd: home.to_path_buf(),
                env: env.into_iter().collect(),
                capture_stdout: true,
                pipe_stdin: true,
            })
            .map_err(|error| error.to_string())?;
            let (stdin, stdout, mut stderr) = handle.take_stdio().ok_or("it has no streams")?;
            tokio::spawn(async move {
                let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
            });
            let running = ().serve((stdout, stdin)).await;
            (running.map_err(|_| "it does not speak MCP")?, Some(handle))
        }
        _ => return Err("its transport is not supported".into()),
    };
    let tools = running.list_all_tools().await;
    let tools = tools.map_err(|_| "it did not list its tools")?;
    Ok((running, process, tools))
}

/// The name the model calls a tool by, as Claude Code writes it, so a person's rules hold here.
fn tool_id(server: &str, tool: &str) -> String {
    let plain = |c: char| match c {
        c if c.is_ascii_alphanumeric() || c == '_' || c == '-' => c,
        _ => '_',
    };
    let id: String = format!("mcp__{server}__{tool}")
        .chars()
        .map(plain)
        .collect();
    id.chars().take(128).collect()
}

/// The provider takes an object at the top, and no choice between several there.
fn input_schema(mut schema: Value) -> Option<BetaToolInputSchema> {
    let object = schema.as_object_mut()?;
    object.insert("type".into(), "object".into());
    for choice in ["oneOf", "anyOf", "allOf"] {
        object.remove(choice);
    }
    BetaToolInputSchema::try_from(schema).ok()
}

/// What the person always allows and always refuses, from the agent's settings.
fn rules(home: &Path) -> (Vec<String>, HashSet<String>) {
    let settings: Value = std::fs::read(home.join("settings.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let read = |word: &str| {
        let list = settings["permissions"][word].as_array().cloned();
        let list = list.unwrap_or_default().into_iter();
        list.filter_map(|rule| rule.as_str().map(str::to_owned))
            .filter(|rule| rule.starts_with("mcp__"))
            .collect::<Vec<_>>()
    };
    (read("allow"), read("deny").into_iter().collect())
}

fn cut(mut text: String) -> String {
    if text.len() <= RESULT {
        return text;
    }
    let mut end = RESULT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let whole = text.len();
    text.truncate(end);
    text.push_str(&format!(
        "\n[Cut: {end} of {whole} bytes. Ask for a smaller part.]"
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changes_something_asks_the_person_first() {
        let says = |hints: Value| -> ToolAnnotations { serde_json::from_value(hints).unwrap() };
        let (silent, reads, destroys) = (
            says(json!({})),
            says(json!({"readOnlyHint": true})),
            says(json!({"destructiveHint": true})),
        );
        // A tool that says nothing of itself may change something.
        assert_eq!(leave("mail", None, false, false), Leave::Ask);
        assert_eq!(leave("mail", Some(&silent), false, false), Leave::Ask);
        assert_eq!(leave("mail", Some(&reads), false, false), Leave::Run);
        assert_eq!(leave("mail", Some(&destroys), true, false), Leave::Run);
        // Nothing is asked in Auto but what destroys.
        assert_eq!(leave("mail", Some(&silent), false, true), Leave::Run);
        assert_eq!(leave("mail", Some(&destroys), false, true), Leave::Ask);
        assert_eq!(leave("shadows", None, false, false), Leave::Run);
    }

    #[test]
    fn a_tool_keeps_the_name_the_person_s_rules_know() {
        assert_eq!(tool_id("notes", "page.read"), "mcp__notes__page_read");
        assert_eq!(tool_id("notes", &"x".repeat(200)).len(), 128);
    }
}
