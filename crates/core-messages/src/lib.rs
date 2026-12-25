//! Groups of AYLUL agents and their conversation history.

mod bounds;
mod deliveries;
mod error;
mod groups;
mod mentions;
mod model;
mod prompt;
mod replies;
mod send;
mod store;

use core_agents::Agents;
use core_db::Storage;
use core_person::PersonSettings;
use std::sync::Arc;

pub use error::MessagesError;
pub use model::{Address, Group, GroupId, Member, Message, MessageId, MessageKind, Speaker};
pub use replies::MessagesWorker;

pub struct Messages {
    storage: Arc<Storage>,
    agents: Arc<Agents>,
    person: PersonSettings,
    wake: tokio::sync::Notify,
}

impl Messages {
    pub fn new(storage: Arc<Storage>, agents: Arc<Agents>, person: PersonSettings) -> Arc<Self> {
        Arc::new(Self {
            storage,
            agents,
            person,
            wake: tokio::sync::Notify::new(),
        })
    }

    /// What agents call the person, when they gave a name.
    async fn person_name(&self) -> Result<Option<String>, MessagesError> {
        let person = self.person.person().await?;
        Ok(person.aylul_calls_me.or(person.name))
    }
}
