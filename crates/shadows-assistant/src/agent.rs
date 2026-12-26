//! One job: the ACP side: opening a conversation, its choices, and handing a turn to `turn`.
use crate::model::{Brain, DEFAULT_EFFORT, EFFORTS};
use crate::prompt;
use crate::session::History;
use crate::tools::Toolbox;
use crate::turn::{Session, Settings, Turn, blocks};
use agent_client_protocol::v1::schema::{
    AgentCapabilities, CancelNotification, ContentBlock, ForkSessionRequest, ForkSessionResponse,
    InitializeRequest, InitializeResponse, McpServer, Meta, NewSessionRequest, NewSessionResponse,
    PromptRequest, PromptResponse, ResumeSessionRequest, ResumeSessionResponse,
    SessionConfigOption, SessionConfigOptionValue, SetSessionConfigOptionRequest,
    SetSessionConfigOptionResponse,
};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{
    Agent, Client, ConnectTo, Error, Stdio, UntypedMessage, on_receive_notification,
    on_receive_request,
};
use anyhow::Context;
use serde_json::{Value, json};
use shadows_agent::assistant::{LAUNCH_ENV, Launch};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

struct Engine {
    launch: Launch,
    brain: Arc<Brain>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
}

/// Runs until the daemon closes the streams.
pub async fn serve() -> anyhow::Result<()> {
    let launch = std::env::var(LAUNCH_ENV)
        .with_context(|| format!("{LAUNCH_ENV} is not set: only Shadows starts this"))?;
    let launch = serde_json::from_str(&launch).context("the launch is not readable")?;
    connect(launch, Stdio::new()).await
}

pub(crate) async fn connect(
    launch: Launch,
    daemon: impl ConnectTo<Agent> + 'static,
) -> anyhow::Result<()> {
    let engine = Arc::new(Engine {
        brain: Arc::new(Brain::new(&launch)?),
        launch,
        sessions: Mutex::default(),
    });
    let (new, resume, fork, option, cancel, prompt, steer) = (
        engine.clone(),
        engine.clone(),
        engine.clone(),
        engine.clone(),
        engine.clone(),
        engine.clone(),
        engine,
    );
    Agent
        .v1()
        .name("shadows-assistant")
        .on_receive_request(
            async move |r: InitializeRequest, responder, _cx| {
                let capabilities: AgentCapabilities = serde_json::from_value(json!({
                    "sessionCapabilities": {"fork": {}, "resume": {}},
                    "promptCapabilities": {"image": true},
                }))
                .map_err(|error| failed(error.to_string()))?;
                responder.respond(
                    InitializeResponse::new(r.protocol_version).agent_capabilities(capabilities),
                )
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |r: NewSessionRequest, responder, cx: ConnectionTo<Client>| {
                let engine = new.clone();
                cx.spawn(async move { engine.create(r, responder).await })
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |r: ResumeSessionRequest, responder, cx: ConnectionTo<Client>| {
                let engine = resume.clone();
                cx.spawn(async move { engine.resume(r, responder).await })
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |r: ForkSessionRequest, responder, _cx| fork.fork(&r, responder),
            on_receive_request!(),
        )
        .on_receive_request(
            async move |r: SetSessionConfigOptionRequest, responder, _cx| {
                option.set_option(&r, responder)
            },
            on_receive_request!(),
        )
        .on_receive_notification(
            async move |r: CancelNotification, _cx| {
                if let Some(session) = cancel.session(&r.session_id.to_string()) {
                    session.cancel.send_replace(true);
                }
                Ok(())
            },
            on_receive_notification!(),
        )
        .on_receive_request(
            async move |r: PromptRequest, responder, cx: ConnectionTo<Client>| {
                let engine = prompt.clone();
                let worker = cx.clone();
                // Here and not in the turn, which starts beside this: a stop that comes right
                // after the message holds.
                if let Some(session) = engine.session(&r.session_id.to_string()) {
                    session.cancel.send_replace(false);
                }
                cx.spawn(async move { engine.prompt(r, responder, worker).await })
            },
            on_receive_request!(),
        )
        // Last: an `UntypedMessage` matches every method.
        .on_receive_request(
            async move |r: UntypedMessage, responder: Responder<Value>, _cx| {
                if r.method != "_session/steering" {
                    return responder.respond_with_error(Error::method_not_found());
                }
                responder.respond(steer.steer(&r.params))
            },
            on_receive_request!(),
        )
        .connect_to(daemon)
        .await?;
    Ok(())
}

fn failed(reason: impl Into<String>) -> Error {
    Error::new(-32603, reason.into())
}

/// ACP's code for a conversation this home does not hold: the daemon then starts a new one.
fn gone(id: &str) -> Error {
    Error::new(-32002, format!("there is no conversation {id}"))
}

impl Engine {
    fn session(&self, id: &str) -> Option<Arc<Session>> {
        self.sessions.lock().expect("sessions").get(id).cloned()
    }

    async fn open(
        &self,
        id: &str,
        history: History,
        servers: &[McpServer],
        meta: Option<&Meta>,
    ) -> Vec<SessionConfigOption> {
        let meta = meta.cloned().map(Value::Object).unwrap_or_default();
        let home = &self.launch.home;
        let skills = prompt::skills(home);
        let append = meta.pointer("/systemPrompt/append").and_then(Value::as_str);
        let system = prompt::system(home, append, &skills);
        let allowed = meta.pointer("/claudeCode/options/allowedTools");
        let allowed: Vec<String> = allowed
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|name| name.as_str().map(str::to_owned))
            .collect();
        let tools = Toolbox::open(servers, home, allowed, skills).await;
        let session = Arc::new(Session {
            id: id.to_owned(),
            system: match tools.missing.as_slice() {
                [] => system,
                missing => format!(
                    "{system}\n\nThese tool servers were not there when this conversation \
                     opened, so you work without them. Tell the person when you need one:\n- {}",
                    missing.join("\n- ")
                ),
            },
            tools,
            settings: Mutex::new(Settings {
                model: self.launch.model.clone(),
                effort: DEFAULT_EFFORT.into(),
                mode: "acceptEdits".into(),
            }),
            history: tokio::sync::Mutex::new(history),
            always: Mutex::new(HashSet::new()),
            cancel: watch::channel(false).0,
            steer: Mutex::new(None),
        });
        let options = self.options(&session);
        let mut sessions = self.sessions.lock().expect("sessions");
        sessions.insert(id.to_owned(), session);
        options
    }

    async fn create(
        &self,
        r: NewSessionRequest,
        responder: Responder<NewSessionResponse>,
    ) -> Result<(), Error> {
        let id = uuid::Uuid::new_v4().to_string();
        let history = match History::create(&self.launch.home, &id) {
            Ok(history) => history,
            Err(error) => {
                let reason = format!("the conversation could not be created: {error}");
                return responder.respond_with_error(failed(reason));
            }
        };
        let options = self
            .open(&id, history, &r.mcp_servers, r.meta.as_ref())
            .await;
        responder.respond(NewSessionResponse::new(id).config_options(options))
    }

    async fn resume(
        &self,
        r: ResumeSessionRequest,
        responder: Responder<ResumeSessionResponse>,
    ) -> Result<(), Error> {
        let id = r.session_id.to_string();
        match History::open(&self.launch.home, &id) {
            Ok(Some(history)) => {
                let options = self
                    .open(&id, history, &r.mcp_servers, r.meta.as_ref())
                    .await;
                responder.respond(ResumeSessionResponse::new().config_options(options))
            }
            Ok(None) => responder.respond_with_error(gone(&id)),
            Err(error) => responder.respond_with_error(failed(format!(
                "the conversation could not be read: {error}"
            ))),
        }
    }

    fn fork(
        &self,
        r: &ForkSessionRequest,
        responder: Responder<ForkSessionResponse>,
    ) -> Result<(), Error> {
        let (from, id) = (r.session_id.to_string(), uuid::Uuid::new_v4().to_string());
        match History::fork(&self.launch.home, &from, &id) {
            Ok(true) => responder.respond(ForkSessionResponse::new(id)),
            Ok(false) => responder.respond_with_error(gone(&from)),
            Err(error) => responder.respond_with_error(failed(error.to_string())),
        }
    }

    fn set_option(
        &self,
        r: &SetSessionConfigOptionRequest,
        responder: Responder<SetSessionConfigOptionResponse>,
    ) -> Result<(), Error> {
        let Some(session) = self.session(&r.session_id.to_string()) else {
            return responder.respond_with_error(failed("Session not found"));
        };
        let value = match &r.value {
            SessionConfigOptionValue::ValueId { value } => value.to_string(),
            _ => {
                return responder.respond_with_error(failed("this option takes one of its values"));
            }
        };
        let known = match r.config_id.to_string().as_str() {
            "model" => self.brain.models().iter().any(|model| model.id == value),
            "effort" => EFFORTS.iter().any(|(id, _)| *id == value),
            "mode" => MODES.iter().any(|(id, _)| *id == value),
            _ => false,
        };
        if !known {
            return responder.respond_with_error(failed(format!("{value} is not offered")));
        }
        {
            let mut settings = session.settings.lock().expect("settings");
            match r.config_id.to_string().as_str() {
                "model" => settings.model = value,
                "effort" => settings.effort = value,
                _ => settings.mode = value,
            }
        }
        responder.respond(SetSessionConfigOptionResponse::new(self.options(&session)))
    }

    /// The model, the effort when the model takes one, and the mode.
    fn options(&self, session: &Session) -> Vec<SessionConfigOption> {
        let settings = session.settings.lock().expect("settings").clone();
        let select = |id: &str, name: &str, category: &str, now: &str, values: Vec<Value>| {
            json!({
                "id": id, "name": name, "category": category, "type": "select",
                "currentValue": now, "options": values,
            })
        };
        let pair = |(id, name): &(&str, &str)| json!({"value": id, "name": name});
        let models = self.brain.models().iter();
        let models = models
            .map(|m| json!({"value": m.id, "name": m.id}))
            .collect();
        let modes = MODES.iter().map(pair).collect();
        let mut options = vec![
            select("mode", "Mode", "mode", &settings.mode, modes),
            select("model", "Model", "model", &settings.model, models),
        ];
        if self.brain.has_effort(&settings.model) {
            let efforts = EFFORTS.iter().map(pair).collect();
            let effort = &settings.effort;
            options.push(select("effort", "Effort", "thought_level", effort, efforts));
        }
        options
            .into_iter()
            .filter_map(|option| serde_json::from_value(option).ok())
            .collect()
    }

    async fn prompt(
        &self,
        r: PromptRequest,
        responder: Responder<PromptResponse>,
        cx: ConnectionTo<Client>,
    ) -> Result<(), Error> {
        let Some(session) = self.session(&r.session_id.to_string()) else {
            return responder.respond_with_error(failed("Session not found"));
        };
        let turn = Turn {
            session,
            brain: self.brain.clone(),
            cx,
        };
        let (ended, used) = turn.run(blocks(&r.prompt)).await;
        match ended {
            Ok(stop) => {
                let mut response = PromptResponse::new(stop);
                response.usage = serde_json::from_value(used.wire()).ok();
                responder.respond(response)
            }
            // What a failed turn used was used all the same.
            Err(error) => responder.respond_with_error(error.data(json!({ "usage": used.wire() }))),
        }
    }

    /// Says something into the turn that runs; without one the daemon starts a turn with it.
    fn steer(&self, params: &Value) -> Value {
        let session = params["sessionId"].as_str().and_then(|id| self.session(id));
        let said: Vec<ContentBlock> =
            serde_json::from_value(params["prompt"].clone()).unwrap_or_default();
        if let Some(session) = session
            && let Some(steer) = session.steer.lock().expect("steer").as_mut()
        {
            steer.extend(blocks(&said));
            return json!({ "outcome": "injected" });
        }
        json!({ "outcome": "promptRequired", "reason": "noRunningTurn" })
    }
}

/// The ids Shadows' mode policy knows for an assistant.
const MODES: [(&str, &str); 2] = [("acceptEdits", "Ask first"), ("auto", "Auto")];
