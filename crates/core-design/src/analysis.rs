//! How complete the project's analysis and design is: what each area holds, what the person
//! approved, and what is missing or does not agree. It informs; nothing is refused for it.
use std::collections::BTreeSet;

use core_projects::ProjectId;
use serde::Serialize;
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::{
    ApprovalItem, Cardinality, DecisionState, Design, DesignElement, DesignError, ElementContent,
    IdentityView, Stage, StageView, VisionContent, store::DesignStore,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisArea {
    Vision,
    Technologies,
    Tables,
    Flows,
    Screens,
    Identity,
    Decisions,
    Map,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AreaState {
    /// Nothing is written.
    Empty,
    /// Something is missing, does not agree, or waits for the person.
    Open,
    /// Written, consistent and approved.
    Agreed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct AreaReadiness {
    pub area: AnalysisArea,
    pub state: AreaState,
    pub written: usize,
    pub approved: usize,
    pub missing: Vec<String>,
    /// What does not agree with the rest of the design.
    pub conflicts: Vec<String>,
}

/// Something the person can approve now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct PendingApproval {
    pub item: ApprovalItem,
    pub title: String,
}

/// One line of a diagram of the tables. `from` holds the first side of `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Relation {
    pub from: String,
    pub to: String,
    pub kind: Cardinality,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub through: Option<String>,
    /// The foreign key columns of the table that holds them.
    pub columns: Vec<String>,
    pub meaning: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Analysis {
    pub stage: Stage,
    pub areas: Vec<AreaReadiness>,
    /// How many things are missing or do not agree, over every area.
    pub open: usize,
    pub pending: Vec<PendingApproval>,
    pub relations: Vec<Relation>,
    /// The live tables, screens, flows and technologies.
    pub elements: Vec<DesignElement>,
    pub identity: IdentityView,
    /// The id and title of each accepted decision, in the order of the ids.
    #[serde(skip)]
    pub(crate) accepted: Vec<(String, String)>,
    /// How many live Screens have an approved mockup.
    #[serde(skip)]
    pub(crate) designed: usize,
}

impl Design {
    pub async fn analysis(&self, project: &ProjectId) -> Result<Analysis, DesignError> {
        let mut conn = self.store.storage.reader().begin().await?;
        Self::analysis_in(&mut conn, project).await
    }

    pub(crate) async fn analysis_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Analysis, DesignError> {
        let stage = Self::stage_view_in(conn, project).await?;
        let vision = DesignStore::live_vision_in(conn, project).await?;
        let elements = DesignStore::live_elements_in(conn, project).await?;
        let identity = DesignStore::identity_in(conn, project).await?;
        let drawn = DesignStore::approved_mockup_screens_in(conn, project).await?;
        let mut pending = Vec::new();
        for p in DesignStore::list_vision_proposals_in(conn, project).await? {
            if p.status == crate::ProposalStatus::Pending && !p.outdated {
                pending.push(PendingApproval {
                    title: p.text.or(p.old_text).unwrap_or_default(),
                    item: ApprovalItem::Vision { id: p.id },
                });
            }
        }
        let vision_cards = pending.len();
        for p in DesignStore::list_map_proposals_in(conn, project).await? {
            if p.status == crate::ProposalStatus::Pending && !p.outdated {
                pending.push(PendingApproval {
                    title: "Project map".into(),
                    item: ApprovalItem::Map { id: p.id },
                });
            }
        }
        let decisions = Decisions::of(DesignStore::decisions_in(conn, project).await?);
        pending.extend(decisions.waiting.iter().map(|d| PendingApproval {
            title: d.title.clone(),
            item: ApprovalItem::Decision {
                id: d.id.clone(),
                version: d.version,
            },
        }));
        pending.extend(
            elements
                .iter()
                .filter(|e| e.approved_at.is_none())
                .map(|e| PendingApproval {
                    title: e.content.name().into(),
                    item: ApprovalItem::Element {
                        id: e.id.clone(),
                        revision: e.revision,
                    },
                }),
        );
        // Several directions are a choice, so they never join an approval of everything.
        let directions = identity.drafts().count();
        if let (1, Some(draft)) = (directions, identity.drafts().next()) {
            pending.push(PendingApproval {
                title: if draft.label.is_empty() {
                    format!("Identity v{}", draft.version)
                } else {
                    draft.label.clone()
                },
                item: ApprovalItem::Identity {
                    version: draft.version,
                },
            });
        }
        let review = Review {
            elements: &elements,
        };
        let areas = vec![
            vision_area(&vision, vision_cards),
            review.technologies(),
            review.tables(),
            review.flows(),
            review.screens(&drawn),
            identity_area(&identity, directions),
            decisions.area(),
            map_area(&stage),
        ];
        Ok(Analysis {
            stage: stage.stage,
            open: areas
                .iter()
                .map(|a| a.missing.len() + a.conflicts.len())
                .sum(),
            areas,
            pending,
            relations: review.relations(),
            designed: review.designed(&drawn),
            accepted: decisions.accepted,
            elements,
            identity,
        })
    }
}

fn area(
    area: AnalysisArea,
    written: usize,
    approved: usize,
    missing: Vec<String>,
    conflicts: Vec<String>,
) -> AreaReadiness {
    let state = if written == 0 {
        AreaState::Empty
    } else if approved < written || !missing.is_empty() || !conflicts.is_empty() {
        AreaState::Open
    } else {
        AreaState::Agreed
    };
    AreaReadiness {
        area,
        state,
        written,
        approved,
        missing,
        conflicts,
    }
}

fn vision_area(vision: &VisionContent, cards: usize) -> AreaReadiness {
    let fields = [
        ("purpose", vision.purpose.len()),
        ("users", vision.users.len()),
        ("goals", vision.goals.len()),
        ("boundaries", vision.boundaries.len()),
        ("technical direction", vision.technical_direction.len()),
    ];
    let approved: usize = fields.iter().map(|(_, n)| n).sum();
    let missing = fields
        .iter()
        .filter(|(_, n)| *n == 0)
        .map(|(name, _)| format!("no {name} approved yet"))
        .collect();
    area(
        AnalysisArea::Vision,
        approved + cards,
        approved,
        missing,
        vec![],
    )
}

fn identity_area(view: &IdentityView, directions: usize) -> AreaReadiness {
    let mut missing = Vec::new();
    let mut conflicts = Vec::new();
    match &view.current {
        None => missing.push("no name, colours or type yet".into()),
        Some(current) => {
            if current.content.light.is_empty() {
                missing.push("no colours yet".into());
            }
            if current.content.typography == crate::IdentityType::default() {
                missing.push("no fonts yet".into());
            }
            conflicts.extend(current.contrast.iter().map(|low| {
                format!(
                    "{} on {} is hard to read in the {} scheme ({}:1, below 4.5:1)",
                    low.text, low.background, low.scheme, low.ratio
                )
            }));
        }
    }
    if directions > 1 {
        missing.push(format!(
            "{directions} directions wait for the person to choose one"
        ));
    }
    let approved = usize::from(
        view.current
            .as_ref()
            .is_some_and(|c| c.approved_at.is_some()),
    );
    area(
        AnalysisArea::Identity,
        approved + directions,
        approved,
        missing,
        conflicts,
    )
}

fn map_area(stage: &StageView) -> AreaReadiness {
    let approved = usize::from(stage.map_revision > 0);
    let missing = if approved == 0 {
        vec!["no map yet: it comes once the design is agreed".into()]
    } else {
        stage
            .missing
            .iter()
            .map(|part| format!("no {part} part"))
            .collect()
    };
    area(
        AnalysisArea::Map,
        approved,
        approved,
        missing,
        stage.drift.clone(),
    )
}

struct Decisions {
    /// The id and title of each accepted decision, in the order of the ids.
    accepted: Vec<(String, String)>,
    waiting: Vec<crate::DecisionRecord>,
}

impl Decisions {
    /// Records come by id then version, so an id's last record is its latest.
    fn of(records: Vec<crate::DecisionRecord>) -> Self {
        let mut accepted: Vec<(String, String)> = Vec::new();
        let mut waiting: Vec<crate::DecisionRecord> = Vec::new();
        for record in records {
            waiting.retain(|other| other.id != record.id);
            match record.state {
                DecisionState::Accepted => {
                    accepted.retain(|(id, _)| *id != record.id);
                    accepted.push((record.id, record.title));
                }
                DecisionState::Proposed if record.withdrawn_at.is_none() => waiting.push(record),
                _ => {}
            }
        }
        Self { accepted, waiting }
    }

    fn area(&self) -> AreaReadiness {
        area(
            AnalysisArea::Decisions,
            self.accepted.len() + self.waiting.len(),
            self.accepted.len(),
            vec![],
            vec![],
        )
    }
}

/// Reads the live elements against each other.
struct Review<'a> {
    elements: &'a [DesignElement],
}

impl Review<'_> {
    fn of(&self, pick: impl Fn(&ElementContent) -> bool) -> Vec<&DesignElement> {
        self.elements.iter().filter(|e| pick(&e.content)).collect()
    }

    /// The live element of the wanted kind a reference names, by id or by name: what it names
    /// may have been written after it.
    fn find(&self, wanted: &str, pick: impl Fn(&ElementContent) -> bool) -> Option<&DesignElement> {
        self.elements.iter().find(|e| {
            pick(&e.content)
                && (e.id.eq_ignore_ascii_case(wanted)
                    || e.content.name().to_lowercase() == wanted.to_lowercase())
        })
    }

    fn table(&self, wanted: &str) -> Option<&DesignElement> {
        self.find(wanted, |c| matches!(c, ElementContent::Table(_)))
    }

    fn screen(&self, wanted: &str) -> Option<&DesignElement> {
        self.find(wanted, |c| matches!(c, ElementContent::Screen(_)))
    }

    fn area(
        &self,
        name: AnalysisArea,
        found: &[&DesignElement],
        missing: Vec<String>,
        conflicts: Vec<String>,
    ) -> AreaReadiness {
        let approved = found.iter().filter(|e| e.approved_at.is_some()).count();
        area(name, found.len(), approved, missing, conflicts)
    }

    fn technologies(&self) -> AreaReadiness {
        let found = self.of(|c| matches!(c, ElementContent::Technology(_)));
        let mut missing = Vec::new();
        if found.is_empty() {
            missing.push("no technology chosen yet".into());
        }
        for element in &found {
            if let ElementContent::Technology(tech) = &element.content
                && tech.why.is_empty()
            {
                missing.push(format!("{} does not say why it was chosen", said(element)));
            }
        }
        self.area(AnalysisArea::Technologies, &found, missing, vec![])
    }

    fn tables(&self) -> AreaReadiness {
        let found = self.of(|c| matches!(c, ElementContent::Table(_)));
        let mut missing = Vec::new();
        let mut conflicts = Vec::new();
        if found.is_empty() {
            missing.push("no table yet".into());
        }
        let written = self.named_by_flows(|flow| &flow.writes, |name| self.table(name));
        for element in &found {
            let ElementContent::Table(table) = &element.content else {
                continue;
            };
            if !table.columns.iter().any(|c| c.primary_key) {
                missing.push(format!("{} has no primary key", said(element)));
            }
            if written
                .as_ref()
                .is_some_and(|ids| !ids.contains(&element.id))
            {
                missing.push(format!("no flow writes {}", said(element)));
            }
            for relation in &table.relations {
                for named in std::iter::once(&relation.to).chain(&relation.through) {
                    if self.table(named).is_none() {
                        conflicts.push(format!(
                            "{} is related to `{named}`, which is no table",
                            said(element)
                        ));
                    }
                }
                if relation.kind == Cardinality::ManyToMany && relation.through.is_none() {
                    let other = self.table(&relation.to);
                    missing.push(format!(
                        "{} and {} are many to many with no joining table",
                        said(element),
                        other.map_or(relation.to.as_str(), |t| t.content.name())
                    ));
                }
            }
        }
        self.area(AnalysisArea::Tables, &found, missing, conflicts)
    }

    fn flows(&self) -> AreaReadiness {
        let found = self.of(|c| matches!(c, ElementContent::Flow(_)));
        let mut missing = Vec::new();
        let mut conflicts = Vec::new();
        if found.is_empty() {
            missing.push("no business flow yet".into());
        }
        for element in &found {
            let ElementContent::Flow(flow) = &element.content else {
                continue;
            };
            if flow.errors.is_empty() {
                missing.push(format!(
                    "{} says nothing about what can fail",
                    said(element)
                ));
            }
            for (verb, names) in [("reads", &flow.reads), ("writes", &flow.writes)] {
                for named in names.iter().filter(|n| self.table(n).is_none()) {
                    conflicts.push(format!(
                        "{} {verb} `{named}`, which is no table",
                        said(element)
                    ));
                }
            }
            for named in flow.screens.iter().filter(|n| self.screen(n).is_none()) {
                conflicts.push(format!(
                    "{} uses `{named}`, which is no screen",
                    said(element)
                ));
            }
        }
        self.area(AnalysisArea::Flows, &found, missing, conflicts)
    }

    fn designed(&self, drawn: &BTreeSet<String>) -> usize {
        self.of(|c| matches!(c, ElementContent::Screen(_)))
            .iter()
            .filter(|e| drawn.contains(&e.id))
            .count()
    }

    fn screens(&self, drawn: &BTreeSet<String>) -> AreaReadiness {
        let found = self.of(|c| matches!(c, ElementContent::Screen(_)));
        let mut missing = Vec::new();
        if found.is_empty() {
            missing.push("no screen yet".into());
        }
        let used = self.named_by_flows(|flow| &flow.screens, |name| self.screen(name));
        for element in &found {
            if used.as_ref().is_some_and(|ids| !ids.contains(&element.id)) {
                missing.push(format!("no flow reaches {}", said(element)));
            }
        }
        let undrawn: Vec<_> = found.iter().filter(|e| !drawn.contains(&e.id)).collect();
        match undrawn.as_slice() {
            [] => {}
            [one] => missing.push(format!("{} has no approved mockup", said(one))),
            many => missing.push(format!(
                "{} screens have no approved mockup: {}",
                many.len(),
                many.iter()
                    .map(|e| e.content.name())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
        self.area(AnalysisArea::Screens, &found, missing, vec![])
    }

    /// The ids every flow names in one of its lists; none while no flow is written, when it
    /// would say of everything that nothing uses it.
    fn named_by_flows<'s>(
        &self,
        list: impl Fn(&crate::FlowContent) -> &Vec<String>,
        find: impl Fn(&str) -> Option<&'s DesignElement>,
    ) -> Option<BTreeSet<String>> {
        let mut any = false;
        let mut ids = BTreeSet::new();
        for element in self.elements {
            if let ElementContent::Flow(flow) = &element.content {
                any = true;
                let named = list(flow).iter().filter_map(|name| find(name));
                ids.extend(named.map(|e| e.id.clone()));
            }
        }
        any.then_some(ids)
    }

    /// Every relation once: the foreign keys, then what tables say beside them. One that
    /// repeats a foreign key adds nothing.
    fn relations(&self) -> Vec<Relation> {
        let tables: Vec<_> = self
            .elements
            .iter()
            .filter_map(|e| match &e.content {
                ElementContent::Table(table) => Some((e, table)),
                _ => None,
            })
            .collect();
        let mut out: Vec<Relation> = Vec::new();
        for (element, table) in &tables {
            for column in &table.columns {
                let Some(target) = &column.references else {
                    continue;
                };
                out.push(Relation {
                    from: element.id.clone(),
                    to: target.table.clone(),
                    kind: if target.one_to_one {
                        Cardinality::OneToOne
                    } else {
                        Cardinality::ManyToOne
                    },
                    through: None,
                    columns: vec![column.name.clone()],
                    meaning: column.meaning.clone(),
                });
            }
        }
        for (element, table) in &tables {
            for relation in &table.relations {
                let Some(to) = self.table(&relation.to).map(|t| t.id.clone()) else {
                    continue;
                };
                let many = relation.kind == Cardinality::ManyToMany;
                let said_before = out.iter().any(|r| {
                    let same = (r.from == element.id && r.to == to)
                        || (r.from == to && r.to == element.id);
                    same && many == (r.kind == Cardinality::ManyToMany)
                });
                if said_before {
                    continue;
                }
                out.push(Relation {
                    from: element.id.clone(),
                    to,
                    kind: relation.kind,
                    through: relation
                        .through
                        .as_ref()
                        .and_then(|t| self.table(t))
                        .map(|t| t.id.clone()),
                    columns: vec![],
                    meaning: relation.meaning.clone(),
                });
            }
        }
        out
    }
}

fn said(element: &DesignElement) -> String {
    format!("{} ({})", element.content.name(), element.id)
}

impl Analysis {
    /// What is written, in one line.
    pub(crate) fn summary(&self) -> String {
        let mut parts = Vec::new();
        for (wanted, one, many) in [
            (AnalysisArea::Vision, "vision item", "vision items"),
            (AnalysisArea::Technologies, "technology", "technologies"),
            (AnalysisArea::Tables, "table", "tables"),
            (AnalysisArea::Flows, "flow", "flows"),
            (AnalysisArea::Screens, "screen", "screens"),
            (AnalysisArea::Decisions, "decision", "decisions"),
        ] {
            if let Some(a) = self
                .areas
                .iter()
                .find(|a| a.area == wanted && a.written > 0)
            {
                let name = if a.written == 1 { one } else { many };
                let approved = if wanted == AnalysisArea::Screens {
                    format!(
                        "{} descriptions approved, {} designs approved",
                        a.approved, self.designed
                    )
                } else {
                    format!("{} approved", a.approved)
                };
                parts.push(format!("{} {name} ({approved})", a.written));
            }
        }
        if parts.is_empty() {
            "nothing yet".into()
        } else {
            parts.join(", ")
        }
    }

    /// The first open points: what does not agree comes before what is missing.
    pub(crate) fn first_open(&self, max: usize) -> String {
        let conflicts = self.areas.iter().flat_map(|a| &a.conflicts);
        let missing = self
            .areas
            .iter()
            .filter(|a| a.area != AnalysisArea::Map)
            .flat_map(|a| &a.missing);
        let all: Vec<&str> = conflicts.chain(missing).map(String::as_str).collect();
        let mut out = all.iter().take(max).copied().collect::<Vec<_>>().join("; ");
        if all.len() > max {
            out.push_str(&format!("; and {} more", all.len() - max));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DecisionRecord, ScreenContent, stage::StageRules};

    fn project() -> ProjectId {
        serde_json::from_value("p".into()).unwrap()
    }

    fn accepted(id: &str, version: i64, title: &str) -> DecisionRecord {
        DecisionRecord {
            id: id.into(),
            version,
            project_id: project(),
            title: title.into(),
            decision: String::new(),
            rationale: String::new(),
            source: String::new(),
            state: DecisionState::Accepted,
            approved_by: None,
            created_at: String::new(),
            thread_id: None,
            grant_id: None,
            connection_id: None,
            entry_ordinal: None,
            withdrawn_at: None,
        }
    }

    fn screen(id: &str) -> DesignElement {
        DesignElement {
            id: id.into(),
            revision: 1,
            project_id: project(),
            part_id: None,
            outcomes: vec![],
            content: ElementContent::Screen(ScreenContent {
                name: id.into(),
                purpose: String::new(),
                route: None,
                leads_to: vec![],
            }),
            deleted: false,
            written_by: String::new(),
            created_at: String::new(),
            approved_at: None,
        }
    }

    fn analysis(
        records: Vec<DecisionRecord>,
        elements: Vec<DesignElement>,
        drawn: &[&str],
    ) -> Analysis {
        let drawn = drawn.iter().map(|id| id.to_string()).collect();
        let decisions = Decisions::of(records);
        let review = Review {
            elements: &elements,
        };
        Analysis {
            stage: Stage::Idea,
            areas: vec![review.screens(&drawn), decisions.area()],
            open: 0,
            pending: vec![],
            relations: vec![],
            designed: review.designed(&drawn),
            accepted: decisions.accepted,
            elements,
            identity: IdentityView {
                current: None,
                versions: vec![],
            },
        }
    }

    #[test]
    fn without_an_identity_the_designer_hears_the_accepted_decisions() {
        let records = vec![
            accepted("D1", 1, "Phone first"),
            accepted("D7", 1, "Blue"),
            accepted("D7", 2, "Green and Cairo"),
        ];
        let line = StageRules::designer_line(&analysis(records, vec![], &[]));
        assert!(
            line.contains("D1 Phone first; D7 Green and Cairo."),
            "{line}"
        );
        assert!(line.contains("record it with identity_put"), "{line}");

        let line = StageRules::designer_line(&analysis(vec![], vec![], &[]));
        assert!(
            line.contains("No identity yet: propose directions"),
            "{line}"
        );

        let many = (1..=25).map(|n| accepted(&format!("D{n}"), 1, "x"));
        let line = StageRules::designer_line(&analysis(many.collect(), vec![], &[]));
        assert!(
            !line.contains("D5 x") && line.contains(": D6 x; D7 x"),
            "{line}"
        );
        assert!(line.contains("; D25 x."), "{line}");
    }

    #[test]
    fn an_approved_design_is_counted_apart_from_the_description() {
        // E9 has a design, but it is no longer a live Screen.
        let live = ["E1", "E2", "E3"].map(screen).to_vec();
        let written = analysis(vec![], live, &["E1", "E2", "E9"]);
        assert_eq!(
            written.summary(),
            "3 screens (0 descriptions approved, 2 designs approved)"
        );
    }
}
