//! One job: the tools of a session: the MCP servers it was opened with, and its skills.
use crate::prompt::Skill;
use agent_client_protocol::v1::schema::{McpServer, ToolKind};
use anthropic::types::beta::messages::{BetaTool, BetaToolInputSchema, BetaToolUnion};
use rmcp::RoleClient;
use rmcp::ServiceExt;
use rmcp::model::{
    CallToolRequest, CallToolRequestParams, CancelledNotificationParam, ClientCapabilities,
    ClientConfig, ClientRequest, ContentBlock as McpContent, Implementation, RequestId,
    ResourceContents, ServerResult, Tool as McpTool, ToolAnnotations,
};
use rmcp::service::{Peer, PeerRequestOptions, RunningService, ServiceError};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Shadows' own server, whose tools the person never has to allow: they read, and the grant
/// behind them is what holds them to it.
const OURS: &str = "shadows";
const SKILL: &str = "skill";
/// How long a conversation waits for its servers before it opens: less than the daemon gives
/// an engine to open one (`SessionsConfig::setup_wait`).
const READY: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
/// How long a server may take to start. `npx` downloads one the first time it runs, and its
/// tools join the conversation then.
const START: Duration = Duration::from_secs(180);
/// How much of one result the model is given.
const RESULT: usize = 60_000;
/// The pictures a model takes, and how large one may be in base64.
const PICTURES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];
const PICTURE: usize = 5_000_000;

struct Server {
    /// Where the person has it in their list.
    at: usize,
    name: String,
    /// Each by the name the model calls it.
    tools: Vec<(String, McpTool)>,
    running: RunningService<RoleClient, ClientConfig>,
    /// Ends the server's process with the session.
    _process: Option<shadows_process::ProcessHandle>,
}

/// The servers that came up, in the person's order, and those that did not, each with why.
#[derive(Default)]
struct Started {
    servers: Vec<Arc<Server>>,
    failed: Vec<(String, String)>,
}

pub(crate) struct Toolbox {
    /// A server that starts late joins here while the conversation goes on.
    started: Arc<Mutex<Started>>,
    skills: Vec<Skill>,
    rules: Rules,
    /// What the model is told of the servers that were not there when the conversation opened.
    pub(crate) missing: Vec<String>,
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

    fn say(&mut self, text: &str) {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(text);
    }

    /// A picture the model cannot take would have the whole request refused.
    fn show(&mut self, kind: String, data: String) {
        if !PICTURES.contains(&kind.as_str()) {
            self.say(&format!(
                "[A picture of the kind {kind}, which you cannot see.]"
            ));
        } else if data.len() > PICTURE {
            self.say("[A picture that is too large for you to see.]");
        } else {
            self.images.push((kind, data));
        }
    }
}

impl Toolbox {
    /// Starts every server beside the others, and waits for them only so long: one of the
    /// person's that is broken or slow must not cost them the conversation.
    pub(crate) async fn open(
        servers: &[McpServer],
        home: &Path,
        allowed: Vec<String>,
        skills: Vec<Skill>,
    ) -> Self {
        let mut rules = Rules::read(home);
        rules.allow.extend(allowed);
        let started = Arc::<Mutex<Started>>::default();
        let servers = servers.iter().map(|server| match server {
            McpServer::Http(http) => (http.name.clone(), server.clone()),
            McpServer::Stdio(stdio) => (stdio.name.clone(), server.clone()),
            _ => ("unknown".into(), server.clone()),
        });
        let servers: Vec<_> = servers
            .filter(|(name, _)| !rules.denies_server(name))
            .collect();
        let names: Vec<String> = servers.iter().map(|(name, _)| name.clone()).collect();
        let starting = servers.into_iter().enumerate().map(|(at, (name, server))| {
            let join = join(at, name, server, home.to_owned(), started.clone());
            tokio::spawn(join)
        });
        let all = futures_util::future::join_all(starting);
        let _ = tokio::time::timeout(READY, all).await;
        let missing = {
            let started = started.lock().expect("started");
            let up = |name: &String| started.servers.iter().any(|server| server.name == *name);
            let missing = names.iter().filter(|name| !up(name));
            missing
                .map(
                    |name| match started.failed.iter().find(|(n, _)| n == name) {
                        Some((_, reason)) => format!("{name}: {reason}"),
                        None => {
                            format!("{name}: still starting; its tools join yours once it is up")
                        }
                    },
                )
                .collect()
        };
        Self {
            started,
            skills,
            rules,
            missing,
        }
    }

    fn servers(&self) -> Vec<Arc<Server>> {
        self.started.lock().expect("started").servers.clone()
    }

    fn find(&self, id: &str) -> Option<(Arc<Server>, McpTool)> {
        self.servers().into_iter().find_map(|server| {
            let tool = server.tools.iter().find(|(held, _)| held == id)?.1.clone();
            Some((server, tool))
        })
    }

    /// As the model is told of them.
    pub(crate) fn offered(&self) -> Vec<BetaToolUnion> {
        let servers = self.servers();
        let mut tools: Vec<&(String, McpTool)> = servers
            .iter()
            .flat_map(|server| server.tools.iter().map(move |tool| (server, tool)))
            .filter(|(server, (id, _))| self.rules.say(&server.name, id) != Some(Leave::Refuse))
            .map(|(_, tool)| tool)
            .collect();
        // One order and one tool of a name, whichever server came up first.
        tools.sort_by(|a, b| a.0.cmp(&b.0));
        tools.dedup_by(|a, b| a.0 == b.0);
        let mut offered: Vec<BetaToolUnion> = tools
            .into_iter()
            .filter_map(|(id, tool)| {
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
        let Some((server, tool)) = self.find(id) else {
            // `call` says that there is no such tool.
            return Leave::Run;
        };
        let says = self.rules.say(&server.name, id);
        says.unwrap_or_else(|| leave(&server.name, tool.annotations.as_ref(), unattended))
    }

    /// The words a person reads for a call, and what kind of work it is.
    pub(crate) fn describe(&self, id: &str, input: &Value) -> (String, ToolKind) {
        if id == SKILL {
            let name = input["name"].as_str().unwrap_or_default();
            return (format!("Read the skill {name}"), ToolKind::Read);
        }
        let Some((server, tool)) = self.find(id) else {
            return (id.to_owned(), ToolKind::Other);
        };
        let hints = tool.annotations.as_ref();
        let title = (tool.title.clone())
            .or_else(|| hints.and_then(|h| h.title.clone()))
            .unwrap_or_else(|| tool.name.replace(['_', '-'], " "));
        let server = &server.name;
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
        let Some((server, tool)) = self.find(id) else {
            return Answer::failed(format!("There is no tool named {id}."));
        };
        let params = CallToolRequestParams::new(tool.name.to_string())
            .with_arguments(input.as_object().cloned().unwrap_or_default());
        match ask(server.running.peer(), params).await {
            Ok(ServerResult::CallToolResult(result)) => {
                let mut answer = Answer {
                    text: String::new(),
                    images: vec![],
                    failed: result.is_error == Some(true),
                };
                for block in result.content {
                    match block {
                        McpContent::Text(text) => answer.say(&text.text),
                        McpContent::Image(image) => answer.show(image.mime_type, image.data),
                        McpContent::Resource(held) => match held.resource {
                            ResourceContents::TextResourceContents { text, .. } => {
                                answer.say(&text);
                            }
                            ResourceContents::BlobResourceContents {
                                mime_type: Some(kind),
                                blob,
                                ..
                            } if kind.starts_with("image/") => answer.show(kind, blob),
                            ResourceContents::BlobResourceContents { uri, .. } => {
                                answer.say(&format!("[A file you cannot read here: {uri}]"));
                            }
                            _ => answer.say("[Something you cannot read here.]"),
                        },
                        McpContent::ResourceLink(link) => {
                            answer.say(&format!("{}: {}", link.name, link.uri));
                        }
                        McpContent::Audio(_) => answer.say("[A sound, which you cannot hear.]"),
                        _ => answer.say("[Something you cannot read here.]"),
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
            // `this_client` declares no way to answer a server.
            Ok(ServerResult::InputRequiredResult(_)) => {
                Answer::failed("The tool asked for more, and there is no way to answer it here.")
            }
            Ok(_) => could_not(&ServiceError::UnexpectedResponse),
            Err(error) => could_not(&error),
        }
    }
}

fn could_not(error: &ServiceError) -> Answer {
    Answer::failed(format!("The tool could not be called: {error}"))
}

/// Sends one call and waits for its answer, however long it takes.
async fn ask(
    peer: &Peer<RoleClient>,
    params: CallToolRequestParams,
) -> Result<ServerResult, ServiceError> {
    let request = ClientRequest::CallToolRequest(CallToolRequest::new(params));
    let options = PeerRequestOptions::no_options();
    let sent = peer.send_cancellable_request(request, options).await?;
    let mut waiting = Waiting(Some((peer.clone(), sent.id.clone())));
    let answer = sent.await_response().await;
    waiting.0 = None;
    answer
}

/// A call without an answer yet. The library says nothing when one is dropped, and the server
/// would work on for nobody, so this tells it.
struct Waiting(Option<(Peer<RoleClient>, RequestId)>);

impl Drop for Waiting {
    fn drop(&mut self) {
        if let Some((peer, id)) = self.0.take()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(async move {
                let stopped = CancelledNotificationParam::new(Some(id), None);
                let _ = peer.notify_cancelled(stopped).await;
            });
        }
    }
}

/// What a tool is when no rule of the person's names it.
fn leave(server: &str, says: Option<&ToolAnnotations>, unattended: bool) -> Leave {
    let reads = says.and_then(|says| says.read_only_hint) == Some(true);
    let destroys = !reads && says.and_then(|says| says.destructive_hint) == Some(true);
    if server == OURS || reads || (unattended && !destroys) {
        Leave::Run
    } else {
        Leave::Ask
    }
}

/// Starts one server and puts it beside the others, also after the conversation opened.
async fn join(
    at: usize,
    name: String,
    server: McpServer,
    home: PathBuf,
    started: Arc<Mutex<Started>>,
) {
    let opened = tokio::time::timeout(START, start(&server, &home)).await;
    let opened = opened.unwrap_or_else(|_| Err("it did not start in time".into()));
    let mut started = started.lock().expect("started");
    match opened {
        Ok((running, process, tools)) => {
            let named = tools.into_iter();
            let tools = named.map(|tool| (tool_id(&name, &tool.name), tool));
            started.servers.push(Arc::new(Server {
                at,
                tools: tools.collect(),
                name,
                running,
                _process: process,
            }));
            started.servers.sort_by_key(|server| server.at);
        }
        Err(reason) => {
            tracing::warn!(server = %name, %reason, "assistant.server_failed");
            started.failed.push((name, reason));
        }
    }
}

type Opened = (
    RunningService<RoleClient, ClientConfig>,
    Option<shadows_process::ProcessHandle>,
    Vec<McpTool>,
);

/// Who asks, for a server that shows it to the person.
fn this_client() -> ClientConfig {
    let shadows = Implementation::new("shadows", env!("CARGO_PKG_VERSION")).with_title("Shadows");
    ClientConfig::new(ClientCapabilities::default(), shadows)
}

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
            let running = this_client().serve(transport).await;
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
            let running = this_client().serve((stdout, stdin)).await;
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
    plain(&format!("mcp__{server}__{tool}"))
}

fn plain(name: &str) -> String {
    name.chars()
        .take(128)
        .map(|c| match c {
            c if c.is_ascii_alphanumeric() || c == '_' || c == '-' => c,
            _ => '_',
        })
        .collect()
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

/// What the person said of tools once and for all, in the agent's settings.
#[derive(Default)]
struct Rules {
    allow: Vec<String>,
    ask: Vec<String>,
    deny: Vec<String>,
}

impl Rules {
    fn read(home: &Path) -> Self {
        let settings: Value = std::fs::read(home.join("settings.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let read = |word: &str| {
            let list = settings["permissions"][word].as_array().into_iter();
            let list = list.flatten().filter_map(Value::as_str);
            list.filter(|rule| rule.starts_with("mcp__"))
                .map(str::to_owned)
                .collect()
        };
        Self {
            allow: read("allow"),
            ask: read("ask"),
            deny: read("deny"),
        }
    }

    /// What they said of this tool: a no before a question, and a question before a yes.
    fn say(&self, server: &str, id: &str) -> Option<Leave> {
        let named = |rules: &[String]| rules.iter().any(|rule| covers(rule, server, id));
        if named(&self.deny) {
            Some(Leave::Refuse)
        } else if named(&self.ask) {
            Some(Leave::Ask)
        } else {
            named(&self.allow).then_some(Leave::Run)
        }
    }

    /// Whether every tool of `server` is refused, so it need not start.
    fn denies_server(&self, server: &str) -> bool {
        let every = tool_id(server, "");
        self.deny.iter().any(|rule| covers(rule, server, &every))
    }
}

/// Whether a rule names this tool: by its name, by its server's (`mcp__mail`), or by how the
/// name starts (`mcp__mail__*`, `mcp__mail__get_*`).
fn covers(rule: &str, server: &str, id: &str) -> bool {
    match rule.strip_suffix('*') {
        Some(start) => id.starts_with(&plain(start)),
        None => {
            let rule = plain(rule);
            rule == id || rule == plain(&format!("mcp__{server}"))
        }
    }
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
        assert_eq!(leave("mail", None, false), Leave::Ask);
        assert_eq!(leave("mail", Some(&silent), false), Leave::Ask);
        assert_eq!(leave("mail", Some(&reads), false), Leave::Run);
        // Nothing is asked in Auto but what destroys.
        assert_eq!(leave("mail", Some(&silent), true), Leave::Run);
        assert_eq!(leave("mail", Some(&destroys), true), Leave::Ask);
        assert_eq!(leave("shadows", None, false), Leave::Run);
    }

    #[test]
    fn a_rule_of_the_person_s_holds_for_a_tool_and_for_a_whole_server() {
        let list = |rules: &[&str]| rules.iter().map(|rule| (*rule).to_owned()).collect();
        let rules = Rules {
            allow: list(&["mcp__mail__*", "mcp__notes"]),
            ask: list(&["mcp__mail__send"]),
            deny: list(&["mcp__bank", "mcp__shop__*", "mcp__mail__delete_*"]),
        };
        let says = |server: &str, tool: &str| rules.say(server, &tool_id(server, tool));
        assert_eq!(says("mail", "read"), Some(Leave::Run));
        assert_eq!(says("mail", "send"), Some(Leave::Ask));
        assert_eq!(says("mail", "delete.all"), Some(Leave::Refuse));
        assert_eq!(says("notes", "write"), Some(Leave::Run));
        assert_eq!(says("bank", "pay"), Some(Leave::Refuse));
        assert_eq!(says("banks", "pay"), None);
        assert!(rules.denies_server("bank") && rules.denies_server("shop"));
        assert!(!rules.denies_server("mail"));
    }

    #[test]
    fn a_tool_keeps_the_name_the_person_s_rules_know() {
        assert_eq!(tool_id("notes", "page.read"), "mcp__notes__page_read");
        assert_eq!(tool_id("notes", &"x".repeat(200)).len(), 128);
    }
}
