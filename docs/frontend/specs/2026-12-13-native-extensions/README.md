# Extensions · approved visual reference

Mohammed approved this visual direction on 2026-12-13. The second mockup, [Shadows Extensions](shadows-extensions.html), is the only visual authority for the market and Agent access. Project settings and the marketplace lead to the same assignment flow. **Keep this folder when delivery plans are retired.** The implementation proposal needs its own review.

## Open locally

| Reference | Review path |
|---|---|
| [Extensions](shadows-extensions.html) | Open Extensions above Settings. Switch Codex and Claude Code. Search for Figma, preview installation, select a role, save and revisit. Open Superpowers for a CLI-wide example. |

Open the HTML file in a browser from the checkout. Keep [icons.js](icons.js) beside it. It contains a local subset of [Lucide artwork](LICENSE-lucide.txt) rendered from the web dependency. The page shell supplies the color scheme and icons. The content between the approved fragment markers preserves the design shown in the conversation. Changes stay in memory and reload resets the demo. It never contacts Core or a marketplace.

## Visual decisions

- One existing Shadows sidebar. **Extensions** sits directly above the Settings footer. Keep the connection indicator, search, project conversations, workflow tree, narrow navigation and workspace switcher. The abbreviated tree in the prototype shows context. Agent configuration lives inside Project settings.
- Use the visual hierarchy in the reference at 945 × 901. Keep the real sidebar width. Size the content by available panel width. Use one column for a narrow catalog, two when each row has room for icon, title, summary and action. Keep Agent access reachable from the content area when the sidebar collapses. Verify 390 px, 736 px, 945 px and 1440 px. Retain keyboard access, visible focus, reduced motion, light and dark themes and Arabic input direction.
- Follow Shadows typography, violet emphasis, subtle separators, rounded controls and compact status indicators. Reuse the existing Planner layers and designer petals. Use local icons and a CSS illustration for the featured item. Hide that placement when no eligible source item exists. Do not manufacture rankings, badges or loaded counts.
- Provider selector stays visible. The global sections are **Marketplace**, **Installed**, **Skills**, **MCP servers**. Open a detail with Back, CLI, source, included components, scope and explicit actions. Search stays within the active provider. Return to the previous list with the same search and scroll position.
- Use the prototype’s **Project settings → rasid / Agents → Planner or UI/UX Designer** row and **Agent access** list. List plugins first, followed by standalone skills. Opening a plugin shows its description and per-skill switches. Project settings save each switch immediately for this role on the next opening. Remove older or unavailable decisions by saved identity. The marketplace retains its explicit Save access action. Keep existing instructions and local switches under the selected role, with project-wide modes, code access and removal separate. These retained functions have no second visual layout. Keep the Claude installation flow inside UI/UX Designer → Claude Code. Preserve deep links from setup.
- The project action is **Browse marketplace** for native items. **Add from library** remains for managed local items. Preserve role, CLI and project on the round trip. Global access requires an explicit live project. Use the current project as a visible default when launched from that project. Never infer a destination by project order.
- Use **Save access** or **Cancel** on the item detail. Keep the existing instruction editor's own save action. Modes and legacy instant switches keep their immediate semantics with visible saving, failure and retry. Show what takes effect at the next opening. A toggle here cannot promise revocation from an already running process.
- Keep a missing assigned item reachable from **Agent access**. The same detail shows **Extension unavailable**, project, CLI, role and the saved reference. Offer **Revoke access** and **Cancel** for an exact match even when the market is offline. Hide install, uninstall and enable actions. If safe resume is unavailable, explain that a new conversation is required and retain access to the old history.

## Interpretation

Names, counts, supported combinations and installation state in the samples are illustrative. Follow the [Core capability rules](../../../backend/specs/2026-12-13-native-extensions.md) for real controls. Show disabled or read-only explanations for inherited, built-in, unverified or blocked capabilities. Remove an assignment without uninstalling. A CLI uninstall requires separate confirmation of the affected profile.

Keep the [existing visual direction](../2026-11-01-visual-direction.md), [settings dialog](../2026-10-20-settings-dialog-design.md) and [project roles](../../../core/specs/2026-09-24-harness-controls-design.md#project-conversation-roles) as the baseline for surrounding UI. The global Settings dialog still serves local AYLUL imports and MCP secret forms. This reference defines the new native surface only.
