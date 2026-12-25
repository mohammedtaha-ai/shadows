//! Project decisions: a project agent proposes a revision and only the person
//! accepts it, which supersedes the id's earlier accepted revision.
use super::Design;
use crate::{DecisionInput, DecisionRecord, DesignError, Grant, ProjectId};
use core_db::CommandContext;
use core_grants::{Approver, GrantKind};
use core_secrets::{Redactor, Secrets};

impl Design {
    /// A proposed revision with a project event and a card for a Planner's turn. Its words are
    /// stored without secrets, or not at all: the person accepts the very words that stay.
    pub async fn propose_decision(
        &self,
        grant: &Grant,
        command_id: String,
        input: DecisionInput,
    ) -> Result<DecisionRecord, DesignError> {
        let (writer, turn) = self.design_writer(grant, "decision_propose").await?;
        let command_id = if turn.is_none() {
            Self::external_command_id(Some(command_id))?
        } else {
            command_id
        };
        let (principal_kind, principal_id) = writer.principal();
        let ctx = CommandContext {
            agent: None,
            principal_kind: principal_kind.into(),
            principal_id,
            command_id,
            command_kind: "DecisionPropose".into(),
            command_schema_ver: 1,
            request_fingerprint: CommandContext::fingerprint(
                "DecisionPropose",
                &serde_json::to_value(&input)?,
            ),
        };
        let hide = self.decision_redactor(&grant.project_id).await?;
        let input = DecisionInput {
            title: hide.text(&input.title),
            decision: hide.text(&input.decision),
            rationale: hide.text(&input.rationale),
            source: hide.text(&input.source),
            ..input
        };
        self.store
            .propose_decision_in(&ctx, &writer, &grant.project_id, turn.as_ref(), input)
            .await
    }

    /// Every revision of every decision of `project`, by id then version.
    pub async fn decisions(&self, project: &ProjectId) -> Result<Vec<DecisionRecord>, DesignError> {
        self.store.decisions(project).await
    }

    /// `decisions` as an agent of `project` is told of them. What was stored before a value was
    /// saved as a secret may hold it: it is taken out here, and what is stored stays.
    pub async fn decisions_told(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<DecisionRecord>, DesignError> {
        let hide = self.decision_redactor(project).await?;
        let mut decisions = self.store.decisions(project).await?;
        for decision in &mut decisions {
            for text in [
                &mut decision.title,
                &mut decision.decision,
                &mut decision.rationale,
                &mut decision.source,
            ] {
                *text = hide.text(text);
            }
        }
        Ok(decisions)
    }

    /// For the words that agents of `project` propose or are told.
    async fn decision_redactor(&self, project: &ProjectId) -> Result<Redactor, DesignError> {
        let given = [Secrets::project_scope(project.as_str())];
        Ok(self.secrets.redactor(&given).await?)
    }

    /// The person accepts the latest, proposed revision `version` of `id`.
    pub async fn accept_decision(
        &self,
        command_id: String,
        project: &ProjectId,
        id: &str,
        version: i64,
    ) -> Result<DecisionRecord, DesignError> {
        let ctx = CommandContext::user(
            command_id,
            "DecisionAccept",
            serde_json::json!({"project":project,"decision":id,"version":version}),
        );
        self.store
            .accept_decision_in(&ctx, project, id, version, &Approver::Person)
            .await
    }

    /// An external agent accepts the latest, proposed revision `version` of `id`, which
    /// its own connection proposed, after the person said yes to its question.
    pub async fn accept_decision_as_external(
        &self,
        grant: &Grant,
        command_id: Option<String>,
        id: &str,
        version: i64,
    ) -> Result<DecisionRecord, DesignError> {
        if grant.kind != GrantKind::Project {
            return Err(DesignError::GrantScope(
                "the person accepts a Planner's decision on its card".into(),
            ));
        }
        let project = &grant.project_id;
        let (approver, ctx) = self
            .agent_approval(
                grant,
                command_id,
                "DecisionAccept",
                serde_json::json!({"project":project,"decision":id,"version":version}),
            )
            .await?;
        self.store
            .accept_decision_in(&ctx, project, id, version, &approver)
            .await
    }

    /// One revision as `conn` sees it, for a caller's own write.
    pub async fn decision_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
        id: &str,
        version: i64,
    ) -> Result<Option<DecisionRecord>, DesignError> {
        crate::store::DesignStore::decision_in(conn, project, id, version).await
    }
}

/// The text limits a proposed decision must hold.
pub(crate) struct DecisionRules;

impl DecisionRules {
    /// The input with its texts trimmed, or why it is refused.
    pub(crate) fn normalise(mut input: DecisionInput) -> Result<DecisionInput, DesignError> {
        for (name, text, min, max) in [
            ("title", &mut input.title, 1, 200),
            ("decision", &mut input.decision, 1, 4_000),
            ("rationale", &mut input.rationale, 1, 4_000),
            ("source", &mut input.source, 0, 1_000),
        ] {
            *text = text.trim().to_string();
            let length = text.chars().count();
            if length < min || length > max {
                return Err(DesignError::InvalidDecision(format!(
                    "a decision's {name} needs {min} to {max} characters, not {length}"
                )));
            }
        }
        if let Some(id) = &mut input.id {
            *id = id.trim().to_string();
        }
        match (&input.id, input.expected_version) {
            (None, Some(_)) => Err(DesignError::InvalidDecision(
                "a new decision has no expected_version".into(),
            )),
            (Some(id), None) => Err(DesignError::DecisionStale(format!(
                "{id} needs the expected_version of its latest revision"
            ))),
            _ => Ok(input),
        }
    }
}
