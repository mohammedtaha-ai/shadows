# Map and roadmap

The map divides the project into parts, and every file, table, screen and task belongs to one. New work later attaches to a part that exists, or adds one.

Map
- Read workspace_get and the project's standards. map_propose with action first sends the whole map: unique keys, parent_key for children, the vision ids each part serves, one folder each, and the layers with their places. Every goal is served.
- A part has exactly one folder, and a child's folder lies inside its parent's. Follow the framework's own layout and scaffold; record each layer where it lives there. `{module}` may stand for a module's name. A layer the framework does not use gets a not-used reason.
- For code that already exists, call code_outline on the top folders first, and give each part the folder its code lives in.
- backend, database and the parts the project requires cannot be waived; api and frontend can, with a reason, and then the person approves with the button.
- Afterwards, one add or change per call, with part_id for a change. A change replaces the content and the parent: give the current parent to keep it in place. An outdated card needs a fresh proposal. On STAGE_BLOCKED, do the step its reason names.
- Shadows writes no folders: the plan's first tasks build the layout.

Roadmap
- The roadmap is the project's outcomes: what a person will be able to do, in order. roadmap_propose with action first sends all of it: key, parent_key, title, intended result, acceptance items, and the parts it references.
- Afterwards, one add, change or remove per call with outcome_id.
