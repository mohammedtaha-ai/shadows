# Project structures

Mohammed asked for this and approved it on 2026-12-24. This document owns the decision; the code owns
the details.

A **structure** says how a project's code is divided: its part kinds, the layers in each, which layer may
use which, and the rules. Today there is one, compiled in (`crates/core-standards/src/standards.yaml`),
and a project may only add to it. Nothing checks it: agents read it and are trusted.

## What a person gets

1. A library of structures, each with a name and versions. Shadows ships four: **Full** (today's, the
   default), **Small** (for an app of a few features), **Laravel** and **React**.
2. A project uses one version of one structure, chosen when it is created or later. Its own additions
   stay on top, as today.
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
  only the person grants it. It is shown with the structure and can be withdrawn.
- After three refusals in a row of one import, Shadows asks the person in the agent's stead. While
  a request waits, the report is accepted: the question is the person's, not the agent's to repeat.
- A name handed on by a module of an allowed layer is that layer's: the check follows a re-export
  only to excuse an import, or when the module that hands it on is in no layer.
- A project may be set to warn instead of refuse. The default is refuse.

## Shape

- `core-standards` owns the library, versions, a project's choice, additions, exceptions and the proposal.
  A version's content is `BaseStandards` without its number. Shipped versions are written to the table at
  start and never rewritten, so a project on an old one keeps it.
- `shadows-index` reads imports from one file. `codebase` resolves them to project files and answers the
  survey and the layer check. `core-runs` calls the check when an executor reports; `core-plans` checks
  contracts.

## API

```text
GET    /api/structures                       [{id, name, about, shipped, latest, parts, layers, used_by:[{project_id,name,number}], archived}]
POST   /api/structures                       {command_id, name, about, content, from?:{id,number}} -> Structure
GET    /api/structures/{id}?number=          {id, name, about, shipped, versions:[{number, note, created_at}], number, content:{parts, rules}}
POST   /api/structures/{id}/versions         {command_id, expected_latest, note, content} -> Structure   (a shipped one is copied, not changed: the answer has the copy's id)
PUT    /api/structures/{id}                  {command_id, name?, about?, archived?}
GET    /api/structures/{id}/export?number=   a YAML file
POST   /api/structures/import                {command_id, yaml} -> Structure
GET    /api/projects/{id}/structure          {structure:{id,name}, number, latest, newer?:{number, changes:[text]}, enforce:"refuse"|"warn", violations:{count, checked_at}}
                                             misfits:[{part_id|null, title, problems:[text]}]: what in the approved map does not fit
PUT    /api/projects/{id}/structure          {command_id, structure_id, number, enforce} -> the same
GET    /api/projects/{id}/structure/violations   [{path, line, imports, target, from:{part,layer}, to:{part,layer}, allowed:["part.layer"], exception}]
GET    /api/projects/{id}/structure/exceptions   [{id, path, to_layer, reason, state:"asked"|"granted", asked_by, created_at}]
POST   /api/projects/{id}/structure/exceptions        {command_id, path, to_layer, reason}   (the person's: granted at once)
POST   /api/projects/{id}/structure/exceptions/{x}/answer   {command_id, grant}
DELETE /api/projects/{id}/structure/exceptions/{x}
GET    /api/projects/{id}/structure/survey   {index, folders:[{path, files, symbols, kinds:{kind:count}, examples}], uses:[{from, to, count, examples}], unresolved, note}
```

In a violation, `part` is the part's kind and `exception` is the granted one or null. `to_layer`
is `part.layer`.

A proposal is a card in the Planner's conversation, as a map proposal is:
`GET /api/projects/{id}/structure/proposals`, `GET …/{p}` and `POST …/{p}/approve|decline {command_id}`,
each answering the proposal: `{id, thread_id, base|null, changes:[text], new_version, name, about, note,
content, use_here, breaks:[violation], status, outdated|null, created_at, entry_ordinal, made|null}`. Only the person approves one.

A part kind also says what it holds (`holds: [table|screen]`), so a table or a screen of the design finds its
home in any structure, and says `layerless: true` when it has no layers on purpose.

MCP tools: `structure_list`, `structure_get`, `structure_propose`, `structure_survey`,
`structure_exception_ask`. `GET /api/projects/{id}/standards` keeps its shape, with the structure's name
added.
