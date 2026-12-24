//! The project's identity: its name and voice, colours, type and shape, in numbered versions.
use std::collections::BTreeMap;
use std::fmt::Write as _;

use core_db::CommandContext;
use core_grants::{ApprovedBy, Grant};
use core_projects::ProjectId;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::{Design, DesignError, store::DesignStore};

/// Everything has a default, so a direction can start from three colours and grow.
#[derive(
    Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct IdentityContent {
    /// The product's name as people see it.
    pub name: String,
    /// How the product speaks, and what it should feel like.
    #[serde(default)]
    pub voice: String,
    /// Colours of the light scheme by role: background, surface, text, muted, border, primary,
    /// on_primary, secondary, on_secondary, accent, success, warning, danger, and any role of
    /// your own. Values are CSS colours (hex, rgb, hsl, oklch).
    #[serde(default)]
    pub light: BTreeMap<String, String>,
    /// The same roles for the dark scheme; empty when the product has none.
    #[serde(default)]
    pub dark: BTreeMap<String, String>,
    #[serde(default)]
    pub typography: IdentityType,
    /// Corner radius in px.
    #[serde(default)]
    pub radius: Option<f64>,
    /// The spacing unit in px that every gap is a multiple of.
    #[serde(default)]
    pub spacing: Option<f64>,
    #[serde(default)]
    pub density: Density,
    /// A CSS box-shadow for raised surfaces.
    #[serde(default)]
    pub shadow: Option<String>,
    /// Logos and reference images: a project path or a link, and what each is for.
    #[serde(default)]
    pub images: Vec<IdentityImage>,
    /// The component library the interface is built with, such as shadcn/ui.
    #[serde(default)]
    pub components: Option<String>,
    /// Anything else to follow: icon style, motion, when to use which colour.
    #[serde(default)]
    pub notes: String,
}

#[derive(
    Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct IdentityType {
    /// The font family for Arabic text.
    #[serde(default)]
    pub arabic: Option<String>,
    /// The font family for Latin text.
    #[serde(default)]
    pub latin: Option<String>,
    /// The family of headings, when it differs from the text's.
    #[serde(default)]
    pub heading: Option<String>,
    #[serde(default)]
    pub mono: Option<String>,
    /// Body text size in px.
    #[serde(default)]
    pub base_size: Option<f64>,
    /// The ratio from one text size to the next, such as 1.2.
    #[serde(default)]
    pub scale: Option<f64>,
}

#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    ToSchema,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdentityImage {
    pub label: String,
    pub source: String,
}

/// One version of the identity as Design holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Identity {
    pub version: i64,
    /// The name of this direction, such as "Calm green".
    pub label: String,
    pub content: IdentityContent,
    /// Pairs of text and background that are hard to read.
    pub contrast: Vec<LowContrast>,
    pub written_by: String,
    pub created_at: String,
    #[schema(required = true)]
    pub approved_at: Option<String>,
    #[schema(required = true)]
    pub approved_by: Option<ApprovedBy>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LowContrast {
    /// `light` or `dark`.
    pub scheme: String,
    pub text: String,
    pub background: String,
    pub ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct IdentityView {
    /// The approved version, or the newest draft while none is approved.
    #[schema(required = true)]
    pub current: Option<Identity>,
    /// Every version, newest first. Drafts newer than the approved one are the open directions.
    pub versions: Vec<Identity>,
}

impl IdentityView {
    pub(crate) fn drafts(&self) -> impl Iterator<Item = &Identity> {
        self.versions
            .iter()
            .take_while(|v| v.approved_at.is_none())
            .filter(|v| {
                self.current
                    .as_ref()
                    .is_none_or(|c| c.approved_at.is_none() || v.version > c.version)
            })
    }
}

/// What a write of the identity carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct IdentityInput {
    #[serde(default)]
    pub label: String,
    pub content: IdentityContent,
}

impl Design {
    /// A new version from the Planner, the designer or an external agent.
    pub async fn put_identity_for(
        &self,
        grant: &Grant,
        command_id: String,
        input: IdentityInput,
    ) -> Result<Identity, DesignError> {
        let input = IdentityRules::normalise(input)?;
        let (writer, turn) = self.design_writer(grant, "identity_put").await?;
        let (principal_kind, principal_id) = writer.principal();
        let mut ctx =
            CommandContext::user(command_id, "IdentityPut", serde_json::to_value(&input)?);
        ctx.principal_kind = principal_kind.into();
        ctx.principal_id = principal_id;
        self.store
            .put_identity_in(ctx, writer, grant.project_id.clone(), turn, input)
            .await
    }

    /// A new version from the person, such as one with a colour changed.
    pub async fn put_identity(
        &self,
        project: &ProjectId,
        command_id: String,
        input: IdentityInput,
    ) -> Result<Identity, DesignError> {
        let input = IdentityRules::normalise(input)?;
        let ctx = CommandContext::user(
            command_id,
            "IdentityPut",
            serde_json::json!({"project": project, "input": input}),
        );
        self.store
            .put_identity_in(
                ctx,
                core_grants::Writer::Person,
                project.clone(),
                None,
                input,
            )
            .await
    }

    pub async fn identity(&self, project: &ProjectId) -> Result<IdentityView, DesignError> {
        let mut conn = self.store.storage.reader().begin().await?;
        core_projects::Projects::require_live_in(&mut conn, project).await?;
        DesignStore::identity_in(&mut conn, project).await
    }

    /// The theme of `version`, or of the current identity, as CSS variables. A project without
    /// an identity gets a neutral one, so a first screen can be drawn before a choice is made.
    pub async fn theme_css(
        &self,
        project: &ProjectId,
        version: Option<i64>,
    ) -> Result<String, DesignError> {
        let mut conn = self.store.storage.reader().begin().await?;
        core_projects::Projects::require_live_in(&mut conn, project).await?;
        Self::theme_css_in(&mut conn, project, version).await
    }

    pub async fn theme_css_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        version: Option<i64>,
    ) -> Result<String, DesignError> {
        let view = DesignStore::identity_in(conn, project).await?;
        let found = match version {
            Some(version) => Some(
                view.versions
                    .into_iter()
                    .find(|v| v.version == version)
                    .ok_or(core_db::StorageError::NotFound("identity version"))?,
            ),
            None => view.current,
        };
        Ok(found.map(|v| v.content).unwrap_or_default().css())
    }

    /// The current identity in a few lines, for an agent that builds or plans an interface.
    pub async fn identity_text_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Option<String>, DesignError> {
        Ok(DesignStore::identity_in(conn, project)
            .await?
            .current
            .map(|v| v.text()))
    }

    /// The identity's text and theme for the brief of a task that builds an interface.
    pub async fn identity_brief_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Option<IdentityBrief>, DesignError> {
        let found = DesignStore::identity_in(conn, project).await?.current;
        Ok(found
            .filter(|v| v.approved_at.is_some())
            .map(|v| IdentityBrief {
                version: v.version,
                text: v.text(),
                css: v.content.css(),
            }))
    }
}

/// The approved identity as an executor reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct IdentityBrief {
    pub version: i64,
    pub text: String,
    /// The theme's CSS variables.
    pub css: String,
}

struct IdentityRules;

impl IdentityRules {
    fn normalise(mut input: IdentityInput) -> Result<IdentityInput, DesignError> {
        let content = &mut input.content;
        for (what, text, min, max) in [
            ("label", &mut input.label, 0, 100),
            ("name", &mut content.name, 1, 100),
            ("voice", &mut content.voice, 0, 2000),
            ("notes", &mut content.notes, 0, 8000),
        ] {
            *text = text.trim().to_owned();
            let n = text.chars().count();
            if !(min..=max).contains(&n) {
                return Err(invalid(format!(
                    "an identity's {what} needs {min} to {max} characters, not {n}"
                )));
            }
        }
        for (scheme, colours) in [("light", &mut content.light), ("dark", &mut content.dark)] {
            let mut clean = BTreeMap::new();
            for (role, value) in std::mem::take(colours) {
                let role = role.trim().to_lowercase().replace([' ', '-'], "_");
                let value = value.trim().to_owned();
                if role.is_empty()
                    || role.len() > 40
                    || !role.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    return Err(invalid(format!(
                        "a {scheme} colour's role is a short word such as primary, not `{role}`"
                    )));
                }
                if csscolorparser::parse(&value).is_err() {
                    return Err(invalid(format!(
                        "{scheme} {role} is `{value}`, which is not a CSS colour"
                    )));
                }
                clean.insert(role, value);
            }
            *colours = clean;
        }
        for (what, value, min, max) in [
            ("radius", content.radius, 0.0, 100.0),
            ("spacing", content.spacing, 1.0, 64.0),
            ("base_size", content.typography.base_size, 8.0, 40.0),
            ("scale", content.typography.scale, 1.0, 2.0),
        ] {
            if let Some(value) = value
                && !(min..=max).contains(&value)
            {
                return Err(invalid(format!(
                    "an identity's {what} is from {min} to {max}, not {value}"
                )));
            }
        }
        Ok(input)
    }
}

fn invalid(message: String) -> DesignError {
    DesignError::InvalidElement(message)
}

/// The neutral scheme an unset role falls back to.
const NEUTRAL: [(&str, &str, &str); 13] = [
    ("background", "#ffffff", "#111318"),
    ("surface", "#f7f7f8", "#1a1d23"),
    ("text", "#17181c", "#eceef2"),
    ("muted", "#5f6470", "#a3a9b6"),
    ("border", "#e2e4e9", "#2c313a"),
    ("primary", "#2f5bd7", "#7ea2ff"),
    ("on_primary", "#ffffff", "#0b1020"),
    ("secondary", "#e8ecf6", "#262d3d"),
    ("on_secondary", "#1f2a44", "#dfe6f7"),
    ("accent", "#2f5bd7", "#7ea2ff"),
    ("success", "#1c7c4a", "#5fcf95"),
    ("warning", "#9a5b00", "#f0b35a"),
    ("danger", "#b3261e", "#ff8a80"),
];

/// Text roles with the background each is read on.
const PAIRS: [(&str, &str); 5] = [
    ("text", "background"),
    ("text", "surface"),
    ("muted", "background"),
    ("on_primary", "primary"),
    ("on_secondary", "secondary"),
];

/// WCAG AA for body text.
const READABLE: f64 = 4.5;

impl IdentityContent {
    /// The theme as CSS variables: `--color-<role>`, `--font-body`, `--font-heading`,
    /// `--font-mono`, `--text-*`, `--radius*`, `--space`, `--shadow`, `--control-height`.
    pub fn css(&self) -> String {
        let mut css = String::from(":root {\n  color-scheme: light");
        if !self.dark.is_empty() {
            css.push_str(" dark");
        }
        css.push_str(";\n");
        colours(&mut css, "  ", &self.light, |(_, light, _)| light);
        let t = &self.typography;
        let families = |own: &[&Option<String>], last: &str| {
            let mut out: Vec<String> = own
                .iter()
                .filter_map(|f| f.as_deref())
                .flat_map(|f| f.split(','))
                .map(|f| f.replace(['"', '\'', ';', '{', '}', '\\', '\n', '<'], ""))
                .map(|f| f.trim().to_owned())
                .filter(|f| !f.is_empty())
                .map(|f| format!("\"{f}\""))
                .collect();
            out.dedup();
            out.push(last.into());
            out.join(", ")
        };
        let body = families(&[&t.latin, &t.arabic], "system-ui, sans-serif");
        let heading = families(&[&t.heading, &t.latin, &t.arabic], "system-ui, sans-serif");
        let mono = families(&[&t.mono], "ui-monospace, monospace");
        let base = t.base_size.unwrap_or(16.0);
        let scale = t.scale.unwrap_or(1.2);
        let radius = self.radius.unwrap_or(8.0);
        let space = self.spacing.unwrap_or(4.0);
        let control = match self.density {
            Density::Compact => 32,
            Density::Comfortable => 40,
            Density::Spacious => 48,
        };
        let _ = writeln!(css, "  --font-body: {body};");
        let _ = writeln!(css, "  --font-heading: {heading};");
        let _ = writeln!(css, "  --font-mono: {mono};");
        for (name, step) in [
            ("sm", -1),
            ("base", 0),
            ("lg", 1),
            ("xl", 2),
            ("2xl", 3),
            ("3xl", 4),
        ] {
            let _ = writeln!(css, "  --text-{name}: {:.1}px;", base * scale.powi(step));
        }
        let _ = writeln!(css, "  --radius: {radius}px;");
        let _ = writeln!(css, "  --radius-sm: {}px;", radius / 2.0);
        let _ = writeln!(css, "  --radius-lg: {}px;", radius * 1.5);
        let _ = writeln!(css, "  --space: {space}px;");
        let _ = writeln!(css, "  --control-height: {control}px;");
        let shadow = self
            .shadow
            .as_deref()
            .filter(|s| !s.contains([';', '{', '}', '<']))
            .unwrap_or("0 1px 2px rgb(0 0 0 / 0.08)");
        let _ = writeln!(css, "  --shadow: {shadow};\n}}");
        if !self.dark.is_empty() {
            css.push_str(
                "@media (prefers-color-scheme: dark) {\n  :root:not([data-theme=\"light\"]) {\n",
            );
            colours(&mut css, "    ", &self.dark, |(_, _, dark)| dark);
            css.push_str("  }\n}\n:root[data-theme=\"dark\"] {\n");
            colours(&mut css, "  ", &self.dark, |(_, _, dark)| dark);
            css.push_str("}\n");
        }
        css
    }

    pub(crate) fn low_contrast(&self) -> Vec<LowContrast> {
        let mut low = Vec::new();
        for (scheme, colours) in [("light", &self.light), ("dark", &self.dark)] {
            for (text, background) in PAIRS {
                let (Some(on), Some(under)) =
                    (luminance(colours, text), luminance(colours, background))
                else {
                    continue;
                };
                let ratio = (on.max(under) + 0.05) / (on.min(under) + 0.05);
                if ratio < READABLE {
                    low.push(LowContrast {
                        scheme: scheme.into(),
                        text: text.into(),
                        background: background.into(),
                        ratio: (ratio * 10.0).round() / 10.0,
                    });
                }
            }
        }
        low
    }
}

/// Every neutral role, the identity's own value where it has one, then the roles it adds.
fn colours(
    css: &mut String,
    indent: &str,
    own: &BTreeMap<String, String>,
    neutral: impl Fn((&str, &'static str, &'static str)) -> &'static str,
) {
    for row in NEUTRAL {
        let value = own.get(row.0).map_or(neutral(row), String::as_str);
        let _ = writeln!(css, "{indent}--color-{}: {value};", row.0.replace('_', "-"));
    }
    for (role, value) in own {
        if !NEUTRAL.iter().any(|(known, ..)| known == role) {
            let _ = writeln!(css, "{indent}--color-{}: {value};", role.replace('_', "-"));
        }
    }
}

fn luminance(colours: &BTreeMap<String, String>, role: &str) -> Option<f64> {
    let [r, g, b, _] = csscolorparser::parse(colours.get(role)?)
        .ok()?
        .to_linear_rgba();
    Some(0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b))
}

impl Identity {
    /// Short enough to ride every turn that needs it.
    pub fn text(&self) -> String {
        let c = &self.content;
        let mut out = format!(
            "Identity v{} ({}): {}.",
            self.version,
            if self.approved_at.is_some() {
                "approved"
            } else {
                "draft"
            },
            c.name
        );
        if !c.voice.is_empty() {
            let _ = write!(out, " Voice: {}.", cut(&c.voice, 200).trim_end_matches('.'));
        }
        let key: Vec<_> = ["primary", "accent", "background", "text"]
            .iter()
            .filter_map(|role| c.light.get(*role).map(|v| format!("{role} {v}")))
            .collect();
        if !key.is_empty() {
            let _ = write!(out, " Colours: {}", key.join(", "));
            out.push_str(if c.dark.is_empty() {
                "."
            } else {
                "; a dark scheme too."
            });
        }
        let fonts: Vec<_> = [
            ("Arabic", &c.typography.arabic),
            ("Latin", &c.typography.latin),
            ("headings", &c.typography.heading),
        ]
        .iter()
        .filter_map(|(what, f)| f.as_ref().map(|f| format!("{f} ({what})")))
        .collect();
        if !fonts.is_empty() {
            let _ = write!(out, " Type: {}.", fonts.join(", "));
        }
        if let Some(components) = &c.components {
            let _ = write!(out, " Components: {components}.");
        }
        if !c.notes.is_empty() {
            let _ = write!(out, " Notes: {}.", cut(&c.notes, 300).trim_end_matches('.'));
        }
        out.push_str(
            " Style with its CSS variables: --color-primary, --font-body, --radius, --space.",
        );
        out
    }
}

fn cut(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let mut out: String = line.chars().take(max).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::{IdentityContent, IdentityInput, IdentityRules};

    fn identity(json: serde_json::Value) -> IdentityContent {
        let content = serde_json::from_value(json).unwrap();
        let input = IdentityInput {
            label: String::new(),
            content,
        };
        IdentityRules::normalise(input).unwrap().content
    }

    #[test]
    fn a_theme_keeps_its_own_colours_and_fills_the_rest() {
        let css = identity(serde_json::json!({
            "name": "Rasid", "light": {"Primary": "#0f766e", "map-pin": "oklch(0.6 0.2 30)"},
            "typography": {"arabic": "IBM Plex Sans Arabic", "latin": "Inter\"; } body { x"}
        }))
        .css();
        assert!(css.contains("--color-primary: #0f766e;"), "{css}");
        assert!(css.contains("--color-map-pin: oklch(0.6 0.2 30);"), "{css}");
        assert!(css.contains("--color-text: #17181c;"), "{css}");
        assert!(
            !css.contains("body {"),
            "a font name cannot leave its value: {css}"
        );
        assert!(!css.contains("prefers-color-scheme"), "{css}");
    }

    #[test]
    fn unreadable_text_is_reported() {
        let content = identity(serde_json::json!({
            "name": "Rasid",
            "light": {"text": "#111111", "background": "#ffffff", "primary": "#ffe066",
                      "on_primary": "#ffffff"}
        }));
        let low = content.low_contrast();
        assert_eq!(low.len(), 1, "{low:?}");
        assert_eq!(low[0].text, "on_primary");
    }
}
