//! One job: what a Planner turn sends the model — the person's text and the
//! context blocks that follow it.
//!
//! The adapter runs a slash command only when it is the whole prompt; beside
//! another block it reaches the model as plain text. So a text starting with
//! `/` goes alone when it has no images, and the changes and planning context it skipped stay
//! owed until a normal turn can carry them.

use core_plans::{Focus, PlanListing};
use shadows_agent::acp::{ImageBlock, PromptBlock};

/// What the harness and the turn's request supply; none of it is ordered yet.
pub struct PromptParts {
    pub planning: Option<String>,
    pub images: Vec<shadows_agent::acp::ImageBlock>,
    pub text: String,
    /// The harness's facts: what changed since the session last heard, and the stage line.
    pub changes: Option<String>,
    pub stage: String,
    pub focus: Option<String>,
    pub continue_plan: Option<String>,
    /// News that waited for this turn, each as its sender wrote it.
    pub news: Vec<String>,
    /// Where the agent's own change stands that the person has not taken in, or what became of it.
    pub own_work: Option<String>,
    /// What is asked about files that changed with no reason given.
    pub unexplained: Option<String>,
}

/// The blocks of one prompt, in the order they are sent.
pub struct Prompt {
    pub blocks: Vec<PromptBlock>,
    /// A command went without the changes or the planning context, so the session has still to
    /// hear them.
    pub withholds: bool,
    /// It carries the news, the agent's own change and the unexplained files; a command goes
    /// without.
    pub tells: bool,
}

impl Prompt {
    /// Orders the person's text, images, changes since the session last heard,
    /// the planning context, focus, the selected plan, the news, the agent's own
    /// change, the unexplained files, then the stage line.
    pub fn compose(parts: PromptParts) -> Prompt {
        let PromptParts {
            planning,
            text,
            images,
            changes,
            stage,
            focus,
            continue_plan,
            news,
            own_work,
            unexplained,
        } = parts;
        if images.is_empty() && Self::is_command(&text) {
            return Prompt {
                blocks: vec![PromptBlock::Text(text.trim_start().to_string())],
                withholds: changes.is_some() || planning.is_some(),
                tells: false,
            };
        }
        let context = changes
            .into_iter()
            .chain(planning)
            .chain(focus)
            .chain(continue_plan)
            .chain(news)
            .chain(own_work)
            .chain(unexplained)
            .chain(std::iter::once(stage))
            .filter(|part| !part.is_empty())
            .collect();
        Prompt {
            blocks: Self::blocks(text, images, context),
            withholds: false,
            tells: true,
        }
    }

    fn blocks(text: String, images: Vec<ImageBlock>, context: Vec<String>) -> Vec<PromptBlock> {
        std::iter::once(PromptBlock::Text(text))
            .chain(images.into_iter().map(PromptBlock::Image))
            .chain(context.into_iter().map(PromptBlock::Text))
            .collect()
    }

    pub fn steered_blocks(text: &str, stage: &str, images: Vec<ImageBlock>) -> Vec<PromptBlock> {
        let text = if images.is_empty() || stage.is_empty() {
            Self::steered(text, stage)
        } else {
            format!("{text}\n\n{stage}")
        };
        Self::blocks(text, images, Vec::new())
    }

    /// A slash command, even after leading whitespace: a `/` further in is text.
    /// The adapter runs it only with nothing before the `/`, so a command is
    /// sent with that whitespace removed.
    fn is_command(text: &str) -> bool {
        text.trim_start().starts_with('/')
    }

    /// A steered message is one text: the stage line follows it, unless it is a command.
    pub fn steered(text: &str, stage: &str) -> String {
        if Self::is_command(text) {
            text.trim_start().to_string()
        } else if stage.is_empty() {
            text.to_string()
        } else {
            format!("{text}\n\n{stage}")
        }
    }

    /// The context block that tells the Planner which task the person points
    /// at: task `number`, titled `title`, as the turn command read it.
    pub fn focus_block(focus: &Focus, number: u32, title: &str) -> String {
        format!(
            "[Shadows] The person is pointing at task {} (\"{title}\") of plan {}, \
                revision {}. \
             Read the plan with workflow_get before changing it.",
            core_plans::TaskLabel(number),
            focus.workflow_id,
            focus.revision
        )
    }

    /// The context block for a person continuing a plan in a new conversation.
    pub fn continue_plan_block(plan: &PlanListing) -> String {
        format!(
            "[Shadows] The person opened this conversation to continue the plan \"{}\" \
             (plan_id {}, latest version workflow_id {}). \
             Read it with workflow_get before you plan.",
            plan.title, plan.plan_id, plan.id
        )
    }
}
