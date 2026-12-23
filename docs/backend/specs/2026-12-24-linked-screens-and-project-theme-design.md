# Linked screens and a project theme

Status: draft for Mohammed's review, 2026-12-24. He chose the central theme in conversation on
that day. Nothing here is built, and no task enters stages before he approves this document and
then the plan written from it. It is built after L1.
Owner today: [Screen mockups](../../core/specs/2026-10-03-project-planning-workspace-design.md#screen-mockups).
When this is built, that section links here for names, links and the theme.

## What Mohammed asked for

From two screenshots of the Mockups pane on a real project:

1. The pane shows `E15 · v4 · Draft`. It should show the screens' names; the ids stay internal.
2. When several screens are proposed, they are connected, and he can move between them.
3. When screens are proposed for the first time with colors, there is a theme for them, as in
   Google Stitch.

Success: he opens Mockups, reads screen names, presses Play, signs in on the mockup and lands on
the next screen. He compares three themes on one of his own screens, picks one, and every themed
draft takes it without another model call.

## What exists today

| Part | Today |
|---|---|
| Name | `ScreenContent.name` is stored. The mockup list serves `screen_id` only, one row for each saved revision |
| Links | `ScreenContent.leads_to` records the target Screen and when. The preview removes every `href` that is not a fragment, so a mockup cannot lead anywhere |
| Several pages | One mockup may hold several HTML pages. The person changes page from a file list |
| Theme | None. The designer writes colors into each mockup and copies the look of approved ones |
| Approval | A mockup revision's files are immutable, and a task pins one approved revision |
| Isolation | Scripts are off until the person runs them, in a sandboxed frame with no network and no access to the app |

## What others do

- [Stitch](https://blog.google/innovation-and-ai/models-and-research/google-labs/stitch-ai-ui-design/)
  connects screens and plays them as one flow, and carries a design system from project to project.
  Its [SDK](https://github.com/google-labs-code/stitch-sdk) makes 1 to 5 variants of a screen by
  color scheme, layout, font or text, and applies one design system to chosen screens.
- [DESIGN.md](https://github.com/google-labs-code/design.md) is Google's open format: exact tokens
  plus the reasons behind them, written for coding agents. Its version is `alpha`.
- [OpenDesign](https://github.com/nexu-io/open-design) is open source and local-first. The person's
  own coding agent draws pages that follow the project's `DESIGN.md`, shown in a sandboxed frame.

We take the flow, the theme that applies to all screens, and the export. We do not take an
infinite canvas, or a storage format that is still `alpha`.

## Approaches

| Approach | Gives | Costs |
|---|---|---|
| **Central theme (chosen by Mohammed)** | One change recolors every themed draft at once, with no model call | A new record in Core. Mockups drawn before it keep fixed colors until redrawn |
| Instructions to the designer only | Almost nothing to build | Every color change redraws every screen on his subscription, and screens drift apart |
| Recolor finished HTML automatically | Would cover old mockups | It guesses which color means what, and breaks contrast without saying so. Rejected |

## 1. Names

- The pane shows each Screen once, by its name, with a mark when one of its revisions is approved.
- The chosen Screen's revisions are in one menu: `v4 · Draft`, newest first.
- The id appears in the tooltip only. Links, tools and the journal keep using it.
- Two Screens with the same name also show their part's title. A removed Screen keeps its last name.
- The preview's title, the Screen link and the saved-mockup card in the conversation use the name too.

```text
[ Sign in ✓ ] [ Home ] [ Staff ]
Version: v4 · Draft ▾      Theme: Emerald ▾      [ ▶ Play ]  [ Approve ]
```

Core serves the list by Screen, so a Screen with many revisions cannot push another off the page.

## 2. Linked screens

**Marking a link.** The designer puts `data-screen-link="<screen id>"` on the button or link that
leads to another Screen, and `data-page-link="<page>.html"` for another page of the same mockup.

**At save.** Core refuses a `data-screen-link` that names no live Screen of the project, or a
`data-page-link` to a page the mockup does not hold. It answers with two lists the designer acts
on: links drawn but absent from the Screen's `leads_to`, and `leads_to` entries no element carries.
Neither list blocks the save. `leads_to` stays the owner of navigation; a mockup never edits it.

**Play.** Play opens the current Screen, runs its scripts, and follows links:

- It starts from the revision on show. For every other Screen it uses the newest approved
  revision, or the newest draft when none is approved.
- Back returns to the previous Screen, and Restart to the first. The name of the Screen on show,
  its version and Draft or Approved stay visible.
- A link to a Screen with no mockup shows "`<name>` has no mockup yet", with Back.
- In a designer conversation Play still reaches the whole project's Screens.
- Values typed into one Screen do not travel to the next. Each opens in its initial state.
- With Play off, a link does nothing, as today.

**Safety.** The sandbox does not change: scripts only, no network, no app origin. The frame sends
only a target id. The app accepts it from its own preview frame, and only when it names a Screen or
page Core listed for this project. A mockup that forges the message can at most show another mockup
of the same project.

## 3. The project theme

### What it is

One theme for each project, owned by `core-design`, kept in numbered immutable revisions. It holds
values by role, never by hue:

| Group | Roles |
|---|---|
| Colors, light and dark | background, surface, text, muted text, border, primary, text on primary, secondary, text on secondary, success, warning, danger |
| Type | heading font, body font, base size, scale |
| Shape | corner radius, spacing unit, shadow |
| Words | a name, and a few lines on the character and when to use each color |

### How a mockup uses it

The designer links `theme.css` and uses its variables, such as `var(--color-primary)`. It never
supplies that file: the name is reserved, and Core writes it from the theme. A project without a
theme gets a neutral default, so the first Screen can be drawn before a theme is chosen.

On save, Core tells the designer how many literal colors the styles still hold. It does not
refuse them: a logo or an illustration may need its own.

### The first proposal

1. The designer draws one real Screen of the project with `theme.css`.
2. It proposes 3 themes, 5 at most, in one call. In a project that already has a design, the first
   one is read from the existing code.
3. The pane shows that Screen with a switcher: each theme's name and swatches, light and dark.
   Switching asks no model, because the Screen is drawn once.
4. The person picks one, changes a value first if they want, or asks for others.
5. The choice becomes the project's theme, and the designer draws the remaining Screens with it.

**Only the person chooses or changes the theme.** The designer and the Planner propose.

### Changing it later

- The person edits a value or picks another theme. This makes a new theme revision.
- **Drafts** show the new theme at once.
- **Approved revisions keep the theme they were approved with.** They show "Uses theme v1" and a
  button, "Apply the new theme". It creates a new draft with the same files; the person approves
  that draft. The task's pin does not move by itself.
- Approval names the theme revision on show. When the theme changed since the page loaded, Core
  refuses, and the person sees the new look before approving.
- A mockup drawn before themes shows "Fixed colors". Redrawing it is a request to the designer,
  never automatic, because it spends the person's subscription.
- Core computes the contrast of each text and background pair, and warns below 4.5:1. The person
  may keep the value.

### For the executor

A task pins an approved mockup revision, and that revision names its theme revision. The executor
reads `theme.css` and a generated `DESIGN.md` beside the mockup's files, with the exact values that
were approved. The person can download `DESIGN.md` too. Core generates it from the theme and never
reads it back, so a change in the `alpha` format touches one writer.

## Limits

- **Fonts.** The preview has no network, so a theme's font shows only when it is installed on the
  computer; otherwise the next font in its list shows. The pane says so beside the font's name.
- **Images** keep their own colors.
- **Old themes** are never deleted while a mockup revision names them.

## Not in this design

- An infinite canvas, or dragging arrows between Screens.
- Drawing a missing Screen automatically when a link reaches it.
- Importing a theme from a website, a `DESIGN.md` or another project.
- Bundled or downloaded fonts.
- Editing a mockup's elements by hand.
- Theming the real application: the executor builds that from the approved mockup.

What must not happen: a theme change that alters an approved design in silence, a theme change
that starts a model call, or an internal id where a name belongs.

## Calls made here, open to correction

Mohammed chose the central theme. He was shown, in the same question, that drafts change at once
and approved Screens wait for him; this document takes that as agreed. These are the controller's:

1. Play prefers an approved revision over a newer draft for the Screens it reaches.
2. Play starts with scripts running, because pressing it is the person's decision to run them.
3. Three themes by default, five at most.
4. Literal colors are reported and not refused.
5. Fonts are not bundled.

## Order of the work

1. Names. It helps every existing project, and depends on nothing else.
2. Links and Play.
3. The theme.

Each part is useful alone, and its plan task ends with a live check in a browser. The plan names
the routes, tools, types, migrations and tests. Served fields are added only; `API` stays 2.

## Done when

- The pane shows no internal id outside a tooltip.
- On a project with three linked Screens, a person goes from the first to the third and back using
  only the mockup's own buttons.
- Three themes are compared on one Screen with no model call between them.
- After a theme change, the drafts show it, and an approved revision's preview and the files its
  executor reads are byte for byte what they were.
