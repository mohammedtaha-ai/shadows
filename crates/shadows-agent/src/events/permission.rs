//! What a program tells of an action it asks the person to allow, beside its title.
use super::CallKind;
use agent_client_protocol::v1::schema::RequestPermissionRequest;
use serde_json::Value;

/// A thing the program did not send is absent, and none of it is Shadows' own judgement.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct PermissionDetails {
    /// The tool's own name, such as `Bash` or `mcp__github__create_issue`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<CallKind>,
    /// The agent's own words for what it is about to do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Why the person is asked, in the program's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<ToolServer>,
    /// The files, folders and hosts it names.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub targets: Vec<String>,
}

/// The MCP server behind a tool.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct ToolServer {
    pub name: String,
    /// Where its definition came from, as the program names it, such as `project` or `user`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl PermissionDetails {
    fn text(value: &Value) -> Option<String> {
        let text = value.as_str().map(str::trim)?;
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// From an ACP adapter's request. The tool, its kind and most of the files are in the call
    /// it reported just before: `with_call` adds them.
    pub(crate) fn of_request(request: &RequestPermissionRequest) -> Self {
        let call = &request.tool_call;
        let input = call.fields.raw_input.as_ref().unwrap_or(&Value::Null);
        let meta = serde_json::to_value((&request.meta, &call.meta)).unwrap_or_default();
        let reason = Self::text(&meta[0]["jetbrains"]["air"]["permission"]["description"]);
        let server = &meta[1]["claudeCode"]["mcpServer"];
        let mut targets: Vec<_> = (call.fields.locations.iter().flatten())
            .map(|place| place.path.display().to_string())
            .collect();
        if targets.is_empty() {
            targets.extend(Self::text(&input["file_path"]));
        }
        Self {
            tool: call.fields.name.clone(),
            kind: None,
            description: Self::text(&input["description"]),
            reason: reason.map(|told| match told.strip_prefix("Reason: ") {
                Some(reason) => reason.to_owned(),
                None => told,
            }),
            server: Self::text(&server["name"]).map(|name| ToolServer {
                name,
                source: Self::text(&server["source"]),
            }),
            targets,
        }
    }

    /// From the parameters of a Codex approval.
    pub(crate) fn of_codex(params: &Value) -> Self {
        let named = [
            &params["grantRoot"],
            &params["networkApprovalContext"]["host"],
        ];
        Self {
            reason: Self::text(&params["reason"]),
            targets: named.into_iter().filter_map(Self::text).collect(),
            ..Self::default()
        }
    }

    /// The same, with what the call it stands for told before.
    pub(crate) fn with_call(mut self, call: Option<&Self>) -> Self {
        let Some(call) = call else { return self };
        self.tool = self.tool.or_else(|| call.tool.clone());
        self.kind = self.kind.or_else(|| call.kind.clone());
        for target in &call.targets {
            if !self.targets.contains(target) {
                self.targets.push(target.clone());
            }
        }
        self
    }
}
