use std::sync::Arc;

use core_agents::Agents;
use core_extensions::Extensions;
use core_person::PersonSettings;
use core_providers::Providers;
use project_environment::Environment;

/// The configuration dependencies read by a harness opening.
#[derive(Clone)]
pub struct AylulOwners {
    pub providers: Arc<Providers>,
    pub agents: Arc<Agents>,
    pub extensions: Arc<Extensions>,
    pub person: PersonSettings,
    /// The values a project's sessions run with.
    pub environment: Environment,
}
