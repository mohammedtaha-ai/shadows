# Linked screens and a project theme: Plan

> **For the builders:** tasks go through this repo's own roles (`docs/backend/AGENTS.md`,
> `docs/frontend/AGENTS.md`), dependent tasks to one builder in one message. Steps use checkboxes.

Status: **draft for Mohammed's review, 2026-12-24.** Built after L1's PR merges, on a branch cut from
that `main`. Its tasks (B-338 to B-342, F-211 to F-214) stay here until he approves this plan.

**Goal:** the Mockups pane names its screens, the person moves between them by pressing the mockup's own
buttons, and one project theme recolors every themed draft without a model call.

**Architecture:** no new service. `Design` owns the list by Screen, the link rules, the theme, its
proposals and its frozen copy on an approved mockup. `Turns` keeps the task checks around saving and approving.
HTTP and MCP translate. The web plays the flow inside today's sandbox.

**Tech stack:** Rust, SQLx with SQLite, axum, `lol_html`, `cssparser`, React with TanStack Query. No new
dependency.

**Spec:** [Linked screens and a project theme](../specs/2026-12-24-linked-screens-and-project-theme-design.md),
approved by Mohammed on 2026-12-24.

## What the code does today

- `Design::mockups` pages over revisions: 25 rows ordered by `mockup_id`, a hash. A Screen with many
  revisions pushes others to the next page, and the order means nothing to a person.
- `MockupRevision` carries `screen_id` and no name. The name is in `ScreenContent.name`.
- `Bundle::preview` rewrites each page with `lol_html`. It drops every `href` that is not a fragment, keeps
  unknown `data-*` attributes, and inlines a local stylesheet from the mockup's own files. A page that links a
  stylesheet the mockup does not hold is refused.
- `save_mockup_for` prepares outside the writer, then publishes inside it. A replay is answered in `check_draft`
  before any validation.
- `manifest` stores `(files, regions)`. A task's context stores the whole `MockupRevision`, and
  `read_pinned_mockup_file` serves only a path its stored `files` names.
- The app's frame holds a second frame (`interactiveDocument`), both `sandbox="allow-scripts"`, so the page's
  origin is opaque and it cannot reach the app.
- `ErrorCode` is a served enum. `ThreadEntryKind` is too. A journal event's `kind` is a plain string, listed in
  `read_project_events_after`.
- `EARLIER_AGENTS` must gain the outgoing hash whenever `assets/ui-ux.md` changes.

## Decisions this plan makes

1. **One read serves the whole pane:** every live Screen in the elements' own order, with or without mockups. The
   web filters it by designer conversation. Core also says which revision Play opens, so the web holds no rule.
2. **A link is a `data-` attribute,** which already survives the preview. The web adds the click listener, only in Play.
3. **`theme.css` is generated, never stored among a mockup's files.** A page that links it is *themed*.
   Core remembers that at save, so an old mockup with a file of its own by that name keeps it.
4. **Approval stores the generated `theme.css` and `DESIGN.md` text on the revision.** A later change to the
   theme, to the neutral default or to the code that writes these files cannot alter an approved design.
5. **Colors are `#rrggbb` only, and font names are letters, digits, spaces and hyphens.** Theme values are written
   into CSS, so nothing else is accepted.
6. **A theme changed under an approval is `REVISION_CONFLICT`,** the existing code. The web tells it from a changed
   Screen by the Screen's current revision in the list.
7. **A proposal gets no conversation entry of a new kind** (a new served enum value). The designer says it in its
   answer, and the pane shows it.

## Global constraints

- Start at `crates/shadows-core/src/app.rs`. No new service and no second way in. A task that finds no owner
  stops and reports.
- A new operation is one method on one service, with its `contract.yaml` line in the same commit. A new file
  gets its row in `docs/codebase/README.md` or the web code map.
- Served changes are additions only: `API` stays 2. Regenerate `api/openapi.json`
  (`UPDATE_OPENAPI=1 cargo test -p shadows --test openapi`), then `npm run gen:api` in the web task.
- Migrations take the next free number; after L1 that is `0110`. They add tables and nullable columns, and fill
  nothing in.
- No new `fake-acp` or `fake-codex` scenario. Tests call Core, HTTP or MCP in process, on real files and SQLite.
- The frames' sandbox and content policy do not change. No network, no `allow-same-origin`, no `allow-forms`.
- Every new field on `MockupRevision` has a serde default: old command results and task contexts are read back.
- A theme change never starts a model call, and never changes an approved revision.
- Checks per task: the task's tests, then `docs/backend/AGENTS.md` rule 5 or `docs/frontend/AGENTS.md` rule 5.

## Review focus

1. A mockup saved **before** this work, with its own file named `theme.css`: its preview, approval and task files are
   unchanged (B-340).
2. The theme changes **between the page loading and the press on Approve**: nothing is approved, and the person sees
   the new look (B-342, F-214).
3. An attempt that captured its context **before** a theme change reads the same `theme.css` afterwards (B-342).
4. A designer's own script stops a click (an empty form): Play does not move (F-212).
5. A theme value holding `;}` or `url(`: refused, so it never reaches the CSS (B-340).

---

## Backend

### B-338 · The pane's list is by Screen, with names

**Owner:** `Design`.

**Files:** create `crates/core-design/src/screen_mockups.rs`, `crates/core-design/src/store/screen_mockups.rs`;
modify `crates/core-design/src/{lib.rs,store/mod.rs}`, `crates/shadows-core/src/lib.rs`,
`crates/shadows-http/src/{mockups.rs,routes/core.rs}`, `crates/shadows/tests/openapi.rs`,
`crates/shadows/tests/openapi/read_only.rs`. Test: create `crates/shadows/tests/screen_mockups.rs`.

**Produces:**

```rust
pub struct ScreenMockups {
    pub screen_id: String,
    pub name: String,
    pub part_title: Option<String>,   // only when another listed Screen has the same name
    pub removed: bool,
    pub screen_revision: i64,         // the Screen's current revision
    pub play: Option<MockupVersion>,  // newest approved, else newest draft
    pub revisions: Vec<MockupVersion>, // newest first
}
pub struct MockupVersion {
    pub mockup_id: String, pub revision: i64, pub screen_revision: i64,
    pub design_thread_id: ThreadId, pub created_at: String, pub approved_at: Option<String>,
}
Design::screen_mockups(&self, &ProjectId) -> Result<Vec<ScreenMockups>, DesignError>
// GET /api/projects/{id}/mockup-screens  -> { "items": [ScreenMockups] }, operation_id list_mockup_screens
```

- One read snapshot. Every live Screen is listed. A removed Screen is listed only when it has a mockup, with its last
  name. Order: the number in the element id, as `latest_elements` orders it.
- Names compare after trimming, ignoring case.
- The existing `/mockups` route stays: the designer's and the Planner's tools use the same method.

- [ ] **Step 1: failing tests:** `every_live_screen_is_listed_once_with_its_name` (one Screen with 30 revisions and
  one with none: 2 items, 30 revisions newest first, `play` null on the second);
  `play_prefers_the_newest_approved_revision` (v1 approved, v2 draft → v1; none approved → v2);
  `same_names_carry_their_part_title`; `a_removed_screen_keeps_its_last_name`;
  `a_removed_project_is_refused`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p shadows --test openapi --test contract_tests`.
- [ ] **Step 5:** contracts and code map; commit `feat(design): list mockups by screen, with their names`.

### B-339 · A mockup marks where its buttons lead

**Owner:** `Design`; `Turns` passes the answer on.

**Files:** create `crates/core-design/src/mockup_links.rs`; modify `crates/core-design/src/{lib.rs,mockups.rs,store/mockups.rs}`,
`crates/core-turns/src/design_publication.rs`, `crates/shadows-core/src/lib.rs`,
`crates/shadows-mcp/src/mockup_tools.rs`, `crates/core-instructions/assets/ui-ux/role.md`,
`crates/core-projects/assets/ui-ux.md`, `crates/core-projects/src/agent_setup.rs` (the outgoing hash),
`crates/shadows/tests/fixtures/` (the outgoing asset, as its neighbour does). Test: create
`crates/core-design/tests/mockup_links.rs`; modify `crates/shadows/tests/design_sessions.rs`,
`crates/shadows/tests/project_agent_setup.rs`.

**Produces:**

```rust
pub struct SavedMockup {
    #[serde(flatten)] pub revision: MockupRevision,
    pub links_not_in_screen: Vec<String>,    // drawn, absent from the Screen's leads_to
    pub leads_to_without_link: Vec<String>,  // in leads_to, drawn nowhere
}
Turns::save_mockup_for(…) -> Result<SavedMockup, TurnsError>
```

- Attributes: `data-screen-link="E9"`, `data-page-link="states.html"`. All HTML pages of the mockup are read.
- Refused, each naming the page and the value: a Screen that is not live in the project; a page the mockup does not hold
  or that is not HTML; an element with both attributes. The Screen's own id is allowed.
- The refusal comes after the replay check. The two lists are computed from the saved files and the Screen's exact
  revision, both immutable, so a replay answers the same.
- `role.md` and `ui-ux.md` gain the same paragraph: "Connect the screens. Put data-screen-link="<screen id>" on the
  button or link that opens another Screen, using the ids in design_screens, and data-page-link="<page>.html" for
  another page of this mockup. A form that validates first calls preventDefault on the click it stops. After each
  save, read links_not_in_screen and leads_to_without_link: fix the mockup, or tell the person which link the
  Screen's record is missing." `mockup_save`'s description names both attributes.

- [ ] **Step 1: failing tests:** `a_link_to_an_unknown_screen_is_refused` (message holds `index.html` and `E99`, no
  revision saved); `a_page_link_must_name_an_html_page_of_the_mockup`;
  `one_element_cannot_lead_to_a_screen_and_a_page`; `save_reports_links_missing_on_either_side`
  (Screen leads to E2 and E3, page links E3 and E4 → `["E4"]` and `["E2"]`);
  `a_replayed_save_answers_the_same_lists`; `the_preview_keeps_both_attributes`; in `project_agent_setup.rs`, a copy of
  the outgoing asset is `update_available`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p core-design -p core-projects -p core-instructions` and
  `cargo test -p shadows --test design_sessions --test project_agent_setup --test mcp_tools`.
- [ ] **Step 5:** contracts; commit `feat(design): mockups mark the screen a button leads to`.

### B-340 · The project theme and `theme.css`

**Owner:** `Design`.

**Files:** create `crates/core-design/src/{theme.rs,theme_css.rs,theme_contrast.rs}`,
`crates/core-design/src/store/theme.rs`, `crates/core-db/migrations/0110_project_theme.sql`,
`crates/shadows-http/src/theme.rs`; modify `crates/core-design/src/{lib.rs,store/mod.rs,mockups.rs,mockup_bundle.rs,mockup_preview.rs,store/mockups.rs}`,
`crates/core-turns/src/design_publication.rs`, `crates/core-events/src/store.rs`, `crates/shadows-core/src/lib.rs`,
`crates/shadows-http/src/{lib.rs,mockups.rs,routes/core.rs}`, `crates/shadows/tests/openapi.rs`, and the four migration
registries (`base_migrations.sha384`, `migration_checksums.rs`, `storage_contract/schema.rs`, `table-owners.txt`).
Test: create `crates/core-design/tests/theme.rs`, `crates/shadows/tests/project_theme.rs`.

**Produces:**

```rust
pub struct ThemeValues {
    pub name: String,        // 1 to 60 characters
    pub character: String,   // up to 1000
    pub light: ThemeColors, pub dark: ThemeColors,
    pub fonts: ThemeFonts, pub shape: ThemeShape,
}
pub struct ThemeColors { background, surface, text, text_muted, border, primary, on_primary,
    secondary, on_secondary, success, warning, danger }           // each "#rrggbb"
pub struct ThemeFonts { pub heading: Vec<String>, pub body: Vec<String>, // 1 to 4 names each
    pub base_size: u8 /* 12..=24 px */, pub scale: f64 /* 1.05..=1.6 */ }
pub struct ThemeShape { pub radius: u8 /* 0..=32 px */, pub space: u8 /* 2..=16 px */, pub shadow: ThemeShadow }
pub enum ThemeShadow { None, Soft, Strong }
pub enum ThemeScheme { Light, Dark }
pub struct ContrastWarning { pub scheme: ThemeScheme, pub text: String, pub background: String, pub ratio: f64 }
pub struct ProjectTheme { pub revision: i64 /* 0: the neutral default */, pub values: ThemeValues,
    pub contrast: Vec<ContrastWarning> }
pub struct MockupTheme { pub fixed_colors: u32 }                   // B-342 adds `approved_with`
// MockupRevision gains  pub theme: Option<MockupTheme>  — None: "fixed colors"

ThemeValues::check(&self) -> Result<(), DesignError>
ThemeValues::css(&self) -> String   // both schemes; the page's data-theme picks one
ThemeValues::contrast(&self) -> Vec<ContrastWarning>
Design::theme(&self, &ProjectId) -> Result<ProjectTheme, DesignError>
Design::save_theme(&self, ctx: CommandContext, &ProjectId, expected_revision: i64, ThemeValues)
    -> Result<ProjectTheme, DesignError>
// GET /api/projects/{id}/theme ; PUT /api/projects/{id}/theme { command_id, expected_revision, values }
// GET …/preview gains ?scheme=light|dark, light by default
```

- Tables: `project_theme(project_id, revision, values_json, created_at, PRIMARY KEY(project_id, revision))`;
  `mockup_revision` gains nullable `theme_json`.
- **CSS names:** `--color-background`, `--color-surface`, `--color-text`, `--color-text-muted`, `--color-border`,
  `--color-primary`, `--color-on-primary`, `--color-secondary`, `--color-on-secondary`, `--color-success`,
  `--color-warning`, `--color-danger`, `--font-heading`, `--font-body`, `--text-sm`, `--text-base`, `--text-lg`,
  `--text-xl`, `--text-2xl`, `--space`, `--radius`, `--shadow`.
- **One file for the preview and the executor.** Light on `:root`, dark under `@media (prefers-color-scheme: dark)` for
  `:root:not([data-theme="light"])`, and again for `:root[data-theme="dark"]`, each with its `color-scheme`. The HTTP
  wrapper opens every preview with `<html data-theme="light">` or `dark`, from the query. A later `<html>` tag cannot
  replace that attribute, so neither the page nor the computer's own dark mode decides. `Design::mockup_preview` keeps
  its signature. Each font list ends with `system-ui, sans-serif`. Sizes: `base × scale^n`, n from -1 to 3, in px to two decimals.
- **Themed:** any page links a stylesheet that resolves to `theme.css` at the mockup's root. A new save that supplies
  a root file named `theme.css` or `DESIGN.md`, in any letter case, is refused: "Shadows writes theme.css from the
  project's theme; remove it." A row whose `theme_json` is null is read exactly as today.
- `fixed_colors` counts literal colors in the CSS files, `<style>` and `style` attributes: hex, `rgb()`, `hsl()`,
  `oklch()` and the like, and named colors in a declaration's value. `transparent` and `currentColor` do not count.
- **Contrast** pairs, in both schemes: text and text_muted on background and on surface, on_primary on primary,
  on_secondary on secondary. Below 4.5 by the WCAG 2 formula is a warning, never a refusal.
- Only the person saves a theme: the route's command is `CommandContext::user(_, "theme.save", _)`, and no MCP tool calls
  `save_theme`. It journals `ThemeChanged` with identifiers only.

- [ ] **Step 1: failing tests** in `core-design/tests/theme.rs`: `css_writes_every_role_in_both_schemes`;
  `values_that_could_leave_the_css_are_refused` (`#fff`, `red`,
  `#112233;}`, font `x"; url(`); `black_on_white_is_21_and_grey_is_warned` (`#000000`/`#ffffff` = 21.0;
  `#777777`/`#ffffff` = 4.48, warned); `the_neutral_default_has_no_contrast_warning`;
  `literal_colors_are_counted`; `a_supplied_theme_css_is_refused`.
  In `project_theme.rs`: `a_project_starts_with_the_neutral_theme` (revision 0);
  `a_saved_theme_recolors_a_themed_draft_at_once` (same revision, preview before and after);
  `an_older_mockup_with_its_own_theme_css_is_untouched` (row seeded with null `theme_json`);
  `a_stale_theme_save_is_a_revision_conflict`; `a_replayed_save_makes_one_revision`;
  `the_query_chooses_the_scheme_even_when_the_page_names_one`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p core-db -p core-design -p core-events` and
  `cargo test -p shadows --test openapi --test contract_tests --test design_sessions`.
- [ ] **Step 5:** contracts, the SQLite schema spec, code map; commit `feat(design): one theme for a project's mockups`.

### B-341 · The designer proposes themes, and any theme can be previewed

**Owner:** `Design`.

**Files:** create `crates/core-design/src/theme_proposals.rs`, `crates/core-design/src/store/theme_proposals.rs`,
`crates/core-db/migrations/0111_theme_proposals.sql`, `crates/shadows-mcp/src/theme_tools.rs`; modify
`crates/core-design/src/{lib.rs,store/mod.rs,theme.rs,store/theme.rs,mockups.rs}`, `crates/core-turns/src/design_context.rs`,
`crates/core-grants/src/tools.rs`, `crates/core-harness/src/prompt.txt`, `crates/core-events/src/store.rs`,
`crates/shadows-mcp/src/{lib.rs,server.rs}`, `crates/shadows-http/src/{theme.rs,mockups.rs,routes/core.rs}`,
`crates/shadows-core/src/lib.rs`, `crates/core-instructions/assets/ui-ux/{role.md,screen-layout.md}`,
`crates/core-projects/assets/ui-ux.md`, `crates/core-projects/src/agent_setup.rs`, the migration registries,
`crates/shadows/tests/{openapi.rs,mcp_server.rs}`. Test: create `crates/shadows/tests/theme_proposals.rs`;
modify `crates/shadows/tests/project_agent_setup.rs`.

**Produces:**

```rust
pub struct ThemePropose { pub command_id: String, pub sample: MockupRef, pub themes: Vec<ThemeValues> } // 1 to 5
pub struct MockupRef { pub mockup_id: String, pub revision: i64 }
pub struct ThemeProposal { pub id: String, pub thread_id: ThreadId, pub sample: MockupRef,
    pub themes: Vec<ThemeOption>, pub created_at: String }
pub struct ThemeOption { pub values: ThemeValues, pub contrast: Vec<ContrastWarning> }
// ProjectTheme gains  pub proposal: Option<ThemeProposal>  — the pending one
Design::propose_theme(&self, &Grant, ThemePropose) -> Result<ThemeProposal, DesignError>       // MCP theme_propose
Design::dismiss_theme_proposal(&self, ctx, &ProjectId, id: &str) -> Result<ProjectTheme, DesignError>
Design::preview_with_theme(&self, &ProjectId, MockupRef, page, &ThemeValues)
    -> Result<ThemedPreview, DesignError>
pub struct ThemedPreview { pub html: String, pub contrast: Vec<ContrastWarning> }
// POST /api/projects/{id}/theme/proposals/{proposal_id}/dismiss { command_id }
// POST /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/themed-preview { page, scheme, values }
```

- `theme_propose` belongs to the designer (linked and standalone) and the Planner (`GrantKind::Thread`), not to external
  agents or executors. The sample must be a themed revision the caller may read. Names within one call differ.
- One proposal waits per project: a new one replaces it. Saving a theme (B-340) closes it, whatever values were
  saved, so the person can change one before choosing it. It journals `ThemeProposed`.
- `themed-preview` writes nothing and takes no `command_id`. Its `html` is wrapped with the same policy as the saved
  preview, by one shared function. An approved revision may be previewed too; nothing about it changes.
- `design_screen_context` answers `theme`: the revision, the values, and the list of CSS names.
- Designer text, in both assets: "Color comes from the project's theme. Link theme.css, which Shadows writes, and use its
  variables; never save a file by that name. Keep literal colors for logos and illustrations, and bring
  fixed_colors down otherwise. When design_screen_context shows theme revision 0, draw the first Screen with theme.css,
  then call theme_propose with three themes that differ in character, not only in hue. In a project that already has a
  design, make the first one from its existing styles. Then stop and ask the person to choose in Mockups; draw the
  other Screens after they choose. Never redraw a Screen only to change its theme." `prompt.txt` gains one line for the
  Planner: "theme_propose offers the person 1 to 5 themes on a themed mockup; only the person chooses."

- [ ] **Step 1: failing tests:** `three_themes_wait_for_the_person`; `zero_and_six_themes_are_refused`;
  `a_bad_value_names_its_theme` (`theme 2: …`, nothing stored); `a_fixed_color_sample_is_refused`;
  `a_new_proposal_replaces_the_waiting_one`; `choosing_an_edited_theme_closes_the_proposal`;
  `a_dismissed_proposal_leaves_the_theme`; `previewing_a_theme_changes_nothing` (row counts and the saved preview
  equal before and after); `an_external_agent_and_an_executor_have_no_theme_propose`;
  `the_designer_reads_the_theme_in_its_context`; the outgoing asset is `update_available`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p core-db -p core-design -p core-grants -p core-projects -p core-instructions` and
  `cargo test -p shadows --test openapi --test contract_tests --test mcp_server --test mcp_tools --test project_agent_setup`.
- [ ] **Step 5:** contracts, schema spec, code map; commit `feat(design): propose themes and preview them on one screen`.

### B-342 · An approved mockup keeps its theme, and the executor reads it

**Owner:** `Design`; `Turns` keeps the task checks.

**Files:** create `crates/core-design/src/theme_document.rs`, `crates/core-db/migrations/0112_approved_theme.sql`;
modify `crates/core-design/src/{lib.rs,theme.rs,mockups.rs,mockup_bundle.rs,store/mockups.rs}`,
`crates/core-turns/src/design_publication.rs`, `crates/shadows-core/src/lib.rs`,
`crates/shadows-http/src/{mockups.rs,theme.rs,routes/core.rs}`, `crates/core-harness/src/executor.md`, the migration
registries, `crates/shadows/tests/openapi.rs`. Test: `crates/shadows/tests/project_theme.rs`,
`crates/shadows/tests/design_sessions.rs` (`verify_task_mockup`), `crates/core-design/tests/theme.rs`.

**Produces:**

```rust
// MockupTheme gains  #[serde(default)] pub approved_with: Option<i64>
// ProjectTheme gains  pub design_md: String
ThemeValues::design_md(&self) -> String
Turns::approve_mockup(&self, &ProjectId, id, revision, expected_screen: i64, expected_theme: Option<i64>, command_id)
Turns::retheme_mockup(&self, &ProjectId, id: &str, revision: i64, command_id: String)
    -> Result<MockupRevision, TurnsError>
// POST …/approve gains optional expected_theme_revision
// POST /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/retheme { command_id }
```

- `mockup_revision` gains nullable `theme_revision`, `theme_css`, `theme_doc`. Approving a themed draft writes all
  three in the approving transaction.
- **Approving:** the Screen is checked first, as today. Then a themed draft needs `expected_theme_revision` equal to
  the project's theme, else `REVISION_CONFLICT` with the theme's revision; a missing value is refused with
  "Reload the page to approve this design with its theme." It joins the command's fingerprint only when sent.
- **Files:** an approved themed revision's `files` also lists `theme.css` and `DESIGN.md`, with their real size and
  hash, so a task's stored context names them. `read_mockup_file` answers them from the row and checks the
  hash; `Bundle::read` and the 16-file limit see only the supplied files.
- **Preview** of an approved revision uses the stored `theme_css` itself in either scheme, never the project's theme.
- **Retheme** is the person's action on an approved, themed revision whose `approved_with` is not the current theme. It
  copies the supplied files, regions and task evidence into the next revision as a draft by the same designer
  conversation. It refuses when the Screen's current revision moved on. It journals `MockupSaved` and adds no
  conversation entry. The pin of a task does not move.
- **`DESIGN.md`:** front matter `version: alpha`, `name`, `colors` (the light roles, then a `dark` group), `typography`,
  `rounded`, `spacing`; then `## Overview` with the character, `## Colors` with one line for each role, and
  `## Typography`. Values equal `theme.css`. Core never parses it.
- `executor.md`: "When the mockup's files list theme.css, take colors, fonts and spacing from it and from DESIGN.md.
  Put them in the project's own token file; do not copy literal values into components."

- [ ] **Step 1: failing tests:** `an_approved_mockup_keeps_its_theme_byte_for_byte` (approve, save another theme:
  preview in both schemes, `theme.css` and `DESIGN.md` are equal before and after);
  `approving_after_the_theme_changed_is_refused` (409, `current_revision`, still a draft);
  `a_themed_approval_without_its_theme_is_refused`; `a_fixed_color_mockup_is_approved_as_before`;
  `retheme_makes_a_draft_and_leaves_the_pin`; `retheme_with_the_current_theme_is_refused`;
  `retheme_after_the_screen_changed_is_refused`; `a_replayed_retheme_makes_one_draft`;
  `an_old_stored_revision_without_theme_is_read` (JSON recorded from today's shape);
  in `verify_task_mockup`, an executor reads `theme.css` from its saved context after the theme changed.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p core-db -p core-design -p core-turns -p core-plans` and
  `cargo test -p shadows --test openapi --test contract_tests --test design_sessions --test project_theme`.
- [ ] **Step 5:** contracts, schema spec; "Screen mockups" in the project-planning spec links to the design; commit
  `feat(design): an approved mockup keeps the theme it was approved with`.

---

## Web

### F-211 · Screens by name

**Files:** modify `web/src/api/{mockups.ts,schema.d.ts,contract.yaml,transport/deadlines.generated.ts}`,
`web/src/app/mockup-browser.tsx`, `web/src/app/design-handoff.tsx`, `web/src/app/conversation/entry.tsx`,
`web/src/app/conversation/contract.yaml`, `web/src/app/tasks/mockup-references.tsx`, `web/src/app/tasks/contract.yaml`.
Test: `web/src/app/project-state/{mockups-view.test.tsx,design-handoff.test.tsx}`,
`web/src/app/conversation/design-session.test.tsx`, `web/src/app/tasks/task-page.test.tsx`.

**Produces:** `mockupScreensQuery(projectId)` under the `['mockups', projectId]` prefix, so today's events refresh it.

```text
[ Sign in ✓ ] [ Home ] [ Staff ]
Version: v4 · Draft ▾                                   [Approve mockup v4]
```

- One button for each Screen that has a mockup, with its name, `part_title` when served, and a check mark named
  "Approved" when a revision is approved. The tooltip holds the id. A designer conversation lists the Screens and
  revisions it saved, as today.
- Pressing a Screen opens its newest revision. The menu lists its revisions. A link to an exact revision still opens it.
- The Screen link reads "Screen: Sign in"; the frame is "Mockup Sign in v4". The saved-mockup card, the
  hand-off form and a task's references use the name; until it loads they show "Mockup", never the id.
- The revision pager goes. Names take `dir="auto"`.

- [ ] **Step 1: failing tests:** `shows each screen once by name, with the id in its tooltip only`;
  `opens the newest revision and lists the rest`; `opens the exact revision a link names`;
  `tells two screens with one name apart by their part`; `names the screen in the card, the hand-off and the task`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with the frontend checks.
- [ ] **Step 5:** contracts; commit `feat(web): mockups are listed by screen name`.

### F-212 · Play: move between screens

**Files:** create `web/src/app/mockup-play.tsx`; modify `web/src/app/mockup-browser.tsx`,
`web/src/api/contract.yaml`, `docs/frontend/codebase/README.md`. Test: create
`web/src/app/project-state/mockup-play.test.tsx`.

**Produces:** `MockupPlay({ projectId, start, onClose })`; `playDocument(html: string): string`, beside `interactiveDocument`,
which moves here with it.

- Play takes the pane's place: Back, Restart, Close, and "Home · v2 · Approved".
- The listener is added to the inner page only: on `click`, in the bubble phase, it stops when `defaultPrevented`, takes
  `closest('[data-screen-link],[data-page-link]')`, prevents the default and posts
  `{ shadows: 'mockup-link', screen }` or `{ …, page }` to `window.parent.parent`.
- The app accepts a message only from its own inner frame (`frame.contentWindow[0] === event.source`), and only for a
  Screen in `mockupScreensQuery` or an HTML page in the revision's `files`. Anything else is ignored.
- A Screen opens at its `play` revision; the first one stays at the revision on show. Back restores the page too.
- `play` null: "`<name>` has no mockup yet", with Back. A preview that fails shows its error, with Back.
- "Run JavaScript" stays for one page, without links.

- [ ] **Step 1: failing tests:** `follows a link to the next screen and back`; `opens another page of the same mockup`;
  `restart returns to the first screen`; `names a screen that has no mockup`; `ignores a message from another window, an
  unknown screen and a page outside the mockup`; `leaves the listener out when Play is off`;
  `playDocument keeps the sandbox document's policy`; and, on the listener's own function, `does not move when the page
  prevented the click`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with the frontend checks.
- [ ] **Step 5:** contract, code map; commit `feat(web): play a flow of mockups`.

### F-213 · See, choose and change the theme

**Files:** create `web/src/api/theme.ts`, `web/src/app/{mockup-theme.tsx,theme-editor.tsx}`; modify
`web/src/api/{schema.d.ts,contract.yaml,transport/deadlines.generated.ts}`, `web/src/app/mockup-browser.tsx`,
`web/src/app/mockup-play.tsx`, `web/src/stream/{refresh.ts,contract.yaml}`, `docs/frontend/codebase/README.md`.
Test: create `web/src/app/project-state/mockup-theme.test.tsx`; modify the stream's refresh test.

**Produces:** `themeQuery`, `saveTheme`, `dismissThemeProposal`, `themedPreviewQuery` in `api/theme.ts`; a `Theme` line in the
pane: the name, its swatches, Light or Dark, and Edit.

- With a proposal waiting, the line lists its themes with their names and swatches and opens its sample. Choosing one
  previews it through `themed-preview`; **Use this theme** saves it; **Dismiss** closes the proposal. The current theme is
  one of the choices, for comparison.
- **Edit** opens the values in a panel beside the preview: colors with a color input and a hex field, font names, size,
  scale, radius, space, shadow. The preview follows the unsaved values, 300 ms after the last change. Save or Cancel.
- Each contrast warning Core returns is shown by its pair: "Muted text on surface: 3.9:1, below 4.5:1". Save stays
  enabled.
- Beside a font that is not on this computer: "Not installed here. The preview shows the next font." Found by measuring
  one text on a canvas in `"<font>", monospace` and `"<font>", serif` against each fallback alone: equal to both means
  not installed. (`document.fonts.check` answers for page fonts, not for the computer's.) Without a canvas, say nothing.
- Light or Dark applies to the pane and to Play. `ThemeChanged` and `ThemeProposed` refresh the theme and the previews.
- A `REVISION_CONFLICT` on Save keeps the typed values and says the theme changed.

- [ ] **Step 1: failing tests:** `compares the proposed themes on one screen without saving` (only `themed-preview`
  calls); `uses the chosen theme`; `dismisses a proposal`; `previews an edited color before saving`;
  `shows each contrast warning and still saves`; `keeps typed values after a conflict`;
  `dark mode reaches the preview and Play`; `a theme event refreshes the previews`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with the frontend checks.
- [ ] **Step 5:** contracts, code map; commit `feat(web): choose and change the project's theme`.

### F-214 · Approved screens and the new theme

**Files:** modify `web/src/api/{mockups.ts,contract.yaml}`, `web/src/app/{mockup-browser.tsx,mockup-theme.tsx}`. Test:
`web/src/app/project-state/{mockups-view.test.tsx,mockup-theme.test.tsx}`.

- A mockup with no `theme` shows "Fixed colors", with the tooltip "Drawn before the project's theme. Ask the designer to
  redraw it." The theme choices are off for it.
- An approved revision with another `approved_with` shows "Uses theme v1" and **Apply the new theme**, which opens the
  draft it makes. The person approves that draft with the usual button.
- Approving a themed draft sends the theme revision on show. On `REVISION_CONFLICT` the list and theme are read again: a
  Screen whose current revision differs keeps today's message; otherwise it says "The theme changed. Look at it again,
  then approve.", and the button works again once the new preview has loaded.
- **Download DESIGN.md** in the theme line saves `design_md`.

- [ ] **Step 1: failing tests:** `marks a mockup with fixed colors`; `applies the new theme as a draft and opens it`;
  `sends the theme on show with an approval`; `asks to look again when the theme changed`;
  `still sends a changed screen back to its Planner`; `downloads DESIGN.md`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with the frontend checks.
- [ ] **Step 5:** contracts; commit `feat(web): approved mockups wait for the person to apply a new theme`.

---

## Order

1. **Names and links:** B-338 → B-339, one backend builder. Then F-211 → F-212, one web builder. The controller runs
   live check 1 before the next step.
2. **Theme:** B-340 → B-341 → B-342, one backend builder. Then F-213 → F-214, one web builder.
3. One whole-branch review, then the full gate once before the PR.

## Live checks before the PR

The controller runs them in the browser on a disposable project. The designer's turns use Mohammed's subscription, so he
is asked before they start.

1. Three linked Screens: read the names, press Play, go from the first to the third and back with the mockup's own
   buttons. Leave a form empty once, and see that it stays.
2. The designer proposes three themes on one Screen. Compare them in light and dark, change one color, choose it. The
   project's usage shows no model call while comparing.
3. Approve one Screen, change the theme: the drafts change and the approved one does not. Apply the new theme to it, and
   approve that draft.
4. A task that pins the approved mockup: its executor's files list `theme.css` and `DESIGN.md`.
5. Rasid, reading only: its present mockups open, look the same, and say "Fixed colors".

## Done when

Every item under the design's "Done when" is seen, live checks 1 to 5 pass, and the gate is green.

## Not in this plan

What the design leaves out, and a theme proposal in "Waiting for you": it would be a new served kind, and the pane shows it.
