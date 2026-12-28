//! The guides a Planner or an external agent reads when it starts one kind of work. Each is
//! compiled in; a session carries only their names.

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuideTopic {
    Intake,
    Analysis,
    Structure,
    Map,
    Plan,
    Contracts,
    Running,
}

impl GuideTopic {
    pub fn text(self) -> &'static str {
        match self {
            Self::Intake => include_str!("guides/intake.md"),
            Self::Analysis => include_str!("guides/analysis.md"),
            Self::Structure => include_str!("guides/structure.md"),
            Self::Map => include_str!("guides/map.md"),
            Self::Plan => include_str!("guides/plan.md"),
            Self::Contracts => include_str!("guides/contracts.md"),
            Self::Running => include_str!("guides/running.md"),
        }
    }
}
