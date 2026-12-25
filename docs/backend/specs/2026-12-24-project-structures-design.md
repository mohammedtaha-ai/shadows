# Project structures

Mohammed asked for this and approved it on 2026-12-24. This document owns the decision; the code owns
the details.

A **structure** says how a project's code is divided: its part kinds, the layers in each, which layer may
use which, and the rules.

**Built so far:** the four shipped structures with their versions, a project's choice of one, and the
exceptions a person grants, all three on the project's settings page. Nothing checks the code against it
yet: agents are told to keep to it and to report a conflict, and are trusted. Writing
or changing a structure, the survey, the layer check, an agent's asking for an exception, and import and
export are not built.

## What a person gets

1. A library of structures, each with a name and versions. Shadows ships four: **Full** (the default: a
   backend in layers with one owner object, and a database), **Small** (for an app of a few features; no
   part is required), **Laravel** (the layers Laravel itself has, and no owner object of its own) and
   **React** (a frontend alone). A rule's text is written once and has the same id in every structure; a
   structure says which of its parts the rule holds for.
2. A project uses one version of one structure, chosen when it is created or later. Its own additions
   stay on top, as today. Changing it changes no part of an approved map: the answer lists what no longer
   fits, and the person decides. Until then only the parts a change touches are held to the new structure,
   so they can be put right one at a time.
3. The person and the Planner change a structure or write a new one, in conversation or on its page. It is
   saved by name and used in any project.
4. **Take it from a project:** Shadows surveys the folders, what they define and who uses whom; the Planner
   reads the survey, not the code, proposes the structure and lists the files that break it; the person
   decides about each and approves. The project surveyed is only read.
5. A new version changes no project. Each project keeps its version, sees that a newer one exists and what
   differs, and moves when the person says so.
6. Export to a file and import from one.
7. A picture of every structure: parts, layers and who may use whom.

## Shadows holds agents to it

- **When a plan is written:** what a task's contract uses must be usable by at least one layer the task
  writes in. The finding names the two layers and what is allowed.
- **When an executor reports:** Shadows reads the imports of the files the attempt changed, finds the layer
  of each side, and refuses the report when a new import goes where `may_use` does not. The refusal names
  file, line, the two layers and what is allowed, so the executor fixes it in the same turn.
- Only imports the attempt added can refuse it. What an existing project already breaks is listed for the
  person and blocks nothing. An import Shadows cannot resolve is never a violation.
- **An exception** is the person's: a file or folder, the layer it may use, and why. An agent asks for one;
  only the person grants it. It is shown with the structure and can be withdrawn. The Planner is given every
  one that holds, and an executor those its task's files reach. One for a layer the project's structure does
  not have is given to nobody and is listed with what does not fit.

  > **OPEN — an exception that ends.** Built, and an addition to what was approved: an exception may name its
  > end, either the last day it holds (in UTC) or, in words, what has to happen first. After its last day it
  > is still shown, marked expired, and no agent is given it. Shadows cannot tell whether a condition in words
  > is met, so that one holds until the person withdraws it. Closed by Mohammed: keep both, keep the date
  > alone, or drop the end.

- A project may be set to warn instead of refuse. The default is refuse.

## Shape

- `core-standards` owns the library, versions, a project's choice, additions, exceptions and the proposal.
  A version's content is `BaseStandards` without its number. Shipped versions are written to the table at
  start and never rewritten, so a project on an old one keeps it. A project that chose nothing uses `full`;
  when a newer `full` ships, it is kept on the version it was using, as a project that chose is.
- What a turn, a proposal and a map version record is the structure with its version. A row from before
  structures means `full`. A map proposal still waiting when the project's structure changes is outdated.
- `shadows-index` reads imports from one file. `codebase` resolves them to project files and answers the
  survey and the layer check. `core-runs` calls the check when an executor reports; `core-plans` checks
  contracts.

> **OPEN — a project of more than one kind.** A site in Laravel with a client in React, or a server with a
> command line beside it, is one project whose parts are divided in different ways. A project uses one
> structure, so today it takes the nearest one and adds the missing kind as an addition, which has no
> layers. **Recommended: one structure for each part.** The project keeps its structure for the parts that
> name none; a top part of the map may name another, and that part and everything under it are held to it.
> `may_use` then holds inside each such part, and two of them meet only through an `api` contract. It needs
> no new kind of structure, unlike a structure that mixes two, which would be written again for every
> pairing. Before it is built: which rules hold for the whole project, and what a required kind means when
> it is required of one part only. Closed by Mohammed, when a real project needs it.

## API

Built: `GET /api/structures`, `GET /api/structures/{id}`, `GET` and `PUT /api/projects/{id}/structure`, `POST`
and `DELETE` for its exceptions, and the name in `GET /api/projects/{id}/standards`. What is not built is left
out of their answers rather than served as a constant: `shipped`, `archived`, `enforce` and `violations`. In
the list, `parts` and `layers` are counts of the newest version. The project's answer also holds
`does_not_fit`, one line for each thing of its map, additions and exceptions the structure has no place for:
`{what: missing_kind|unknown_kind|unknown_layer|missing_layer|unknown_rule|repeated_addition|added_rule|unknown_exception, ...}`.

`GET /api/projects/{id}/structures` answers the same before the choice: each structure at its newest version,
`{id, name, about, number, parts: [names], does_not_fit}`, held against that project. A map proposal carries
the `structure` it was written for, so its card still names it after the project moves to another.

The exceptions come with the project's structure, not from a list of their own, and every change of one
answers with that structure: `exceptions: [{id, path, to_layer, reason, granted_by, ends, state, created_at}]`,
where `to_layer` is `part.layer`, `state` is `granted` or `expired`, and `ends` is null, `{"on": "YYYY-MM-DD"}`
or `{"when": "words"}`. `POST` takes `ends` too; `DELETE` takes `?command_id=`. The list, `asked` and `answer`
below wait for the first agent that can ask.

```text
GET    /api/structures                       [{id, name, about, shipped, latest, parts, layers, used_by:[{project_id,name,number}], archived}]
POST   /api/structures                       {command_id, name, about, content, from?:{id,number}} -> Structure
GET    /api/structures/{id}?number=          {id, name, about, shipped, versions:[{number, note, created_at}], number, content:{parts, rules}}
POST   /api/structures/{id}/versions         {command_id, expected_latest, note, content} -> Structure   (a shipped one is copied, not changed)
PUT    /api/structures/{id}                  {command_id, name?, about?, archived?}
GET    /api/structures/{id}/export?number=   a YAML file
POST   /api/structures/import                {command_id, yaml} -> Structure
GET    /api/projects/{id}/structure          {structure:{id,name}, number, latest, newer?:{number, changes:[text]}, does_not_fit:[..], enforce:"refuse"|"warn", violations:{count, checked_at}}
PUT    /api/projects/{id}/structure          {command_id, structure_id, number, enforce}
GET    /api/projects/{id}/structure/violations   [{path, line, imports, from:{part,layer}, to:{part,layer}, allowed:[..], exception?}]
GET    /api/projects/{id}/structure/exceptions   [{id, path, to_layer, reason, state:"asked"|"granted", asked_by, created_at}]
POST   /api/projects/{id}/structure/exceptions        {command_id, path, to_layer, reason}   (the person's: granted at once)
POST   /api/projects/{id}/structure/exceptions/{x}/answer   {command_id, grant}
DELETE /api/projects/{id}/structure/exceptions/{x}
GET    /api/projects/{id}/structure/survey   {folders:[{path, files, symbols, kinds, examples}], uses:[{from, to, count, examples}], unresolved}
```

A proposal is a card in the Planner's conversation, as a map proposal is:
`GET /api/projects/{id}/structure/proposals/{p}` and `POST …/{p}/approve|decline`.

MCP tools: `structure_list`, `structure_get`, `structure_propose`, `structure_survey`,
`structure_exception_ask`. `GET /api/projects/{id}/standards` keeps its shape, with the structure's name
added.
