//! The person's word that a file or a folder may use a layer its own may not.
//!
//! Only the person gives one. Shadows can tell that a day has passed; whether a condition in
//! words is met is the person's to say, by withdrawing the exception.

use crate::{EffectiveStandards, LayerRef, Standards, StandardsError};
use core_db::{CommandContext, Storage, StorageError};
use core_projects::ProjectId;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// How an exception ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExceptionEnd {
    /// The last day it holds, `YYYY-MM-DD`, in UTC.
    On(String),
    /// What has to happen first, in the person's words.
    When(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExceptionState {
    Granted,
    /// Its last day has passed: shown to the person, and no longer given to an agent.
    Expired,
}

/// An exception the person granted and did not withdraw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureException {
    pub id: String,
    /// The file or folder it is for, from the project's folder.
    pub path: String,
    /// The layer it may use, as the structure writes it: `part.layer`.
    pub to_layer: String,
    pub reason: String,
    pub granted_by: String,
    #[schema(required)]
    pub ends: Option<ExceptionEnd>,
    pub state: ExceptionState,
    pub created_at: String,
}

/// What the person grants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExceptionGrant {
    pub path: String,
    pub to_layer: String,
    pub reason: String,
    pub ends: Option<ExceptionEnd>,
}

impl Standards {
    pub async fn grant_exception(
        &self,
        command_id: String,
        project: &ProjectId,
        grant: ExceptionGrant,
    ) -> Result<(), StandardsError> {
        let params = serde_json::json!({"project": project, "exception": grant});
        let ctx = CommandContext::user(command_id, "StructureExceptionGrant", params);
        self.store
            .grant(&ctx, project, grant)
            .await
            .map_err(|error| match error {
                StorageError::Constraint(message) => StandardsError::InvalidException(message),
                other => other.into(),
            })
    }

    pub async fn withdraw_exception(
        &self,
        command_id: String,
        project: &ProjectId,
        exception: &str,
    ) -> Result<(), StandardsError> {
        let params = serde_json::json!({"project": project, "exception": exception});
        let ctx = CommandContext::user(command_id, "StructureExceptionWithdraw", params);
        Ok(self.store.withdraw(&ctx, project, exception).await?)
    }
}

impl ExceptionGrant {
    /// The grant as it is kept, with its layer, or why it says too little to be one.
    pub(crate) fn checked(
        self,
        standards: &EffectiveStandards,
        today: &str,
    ) -> Result<(Self, LayerRef), String> {
        let path = self.path.trim().trim_end_matches('/');
        let inside = !path.starts_with('/')
            && !path.contains(['\\', ':', '*'])
            && !path.chars().any(char::is_control)
            && path.split('/').all(|step| !matches!(step, "" | "." | ".."));
        if !inside {
            return Err(format!(
                "\"{path}\" is not a file or a folder of the project, named from the project's folder"
            ));
        }
        let to_layer = self.to_layer.trim();
        let Some(layer) = standards.layer(to_layer) else {
            return Err(format!(
                "\"{to_layer}\" is not a layer of the project's structure, {}; name it as part.layer",
                standards.structure.name
            ));
        };
        let reason = self.reason.trim();
        if reason.is_empty() {
            return Err("an exception needs its reason".into());
        }
        let ends = match &self.ends {
            None => None,
            Some(ExceptionEnd::On(day)) => {
                let day = day.trim();
                if day.len() != 10 || Storage::instant(&format!("{day}T00:00:00Z")).is_err() {
                    return Err(format!("\"{day}\" is not a day written YYYY-MM-DD"));
                }
                if day < today {
                    return Err(format!("{day} has passed"));
                }
                Some(ExceptionEnd::On(day.into()))
            }
            Some(ExceptionEnd::When(words)) if words.trim().is_empty() => {
                return Err("say what has to happen for the exception to end".into());
            }
            Some(ExceptionEnd::When(words)) => Some(ExceptionEnd::When(words.trim().into())),
        };
        let grant = Self {
            path: path.into(),
            to_layer: layer.to_string(),
            reason: reason.into(),
            ends,
        };
        Ok((grant, layer))
    }
}
