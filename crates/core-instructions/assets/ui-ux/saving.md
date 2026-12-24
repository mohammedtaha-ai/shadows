---
name: saving-mockups
description: How a design reaches the person, the Planner and the builders.
---

- Your workspace folder is yours: node_modules, builds, experiments. The project's own files are for
  reading; the builders change those.
- `mockup_save` publishes. Give it the folder a browser opens (`folder`, such as `sign-in/dist`, with
  an index.html) and the readable code behind it (`source`). Shadows reads both from disk, so never
  paste files you already wrote. Small static pages can also go inline in `files`; `update` changes
  only the files you give. Several Screens, or several directions of one, fit in one call.
- Fill in `summary`: it is what the Planner and the builders read instead of your code. On later
  saves leave it out unless it changed.
- The preview is a sandbox without network. Bundle scripts, images and fonts (npm font packages work),
  and use relative paths: in Vite, `base: './'`. Routes live in memory or in the hash.
- A mockup can have many pages; link them with ordinary relative links. Put `data-screen="E7"` on
  whatever opens another Screen, or call `window.shadows.openScreen('E7')`, and the person walks from
  design to design.
- The person approves an exact revision. You never do.
