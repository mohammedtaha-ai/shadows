# Task contracts

A contract is the executor's whole brief: what to build and what must stay true, never how. No function bodies.

- files: every file the task touches, with its exact path, its action (read, create, modify, delete) and its purpose in a few words.
- symbols: each function, method or class the task builds: id (s1), path, kind, name, inputs (name, type_name, meaning), returns (type_name, meaning), behavior as short sentences, errors. Configuration and scaffolding have files and no symbols.
- produces: what other tasks may rely on: id (o1), a symbol_id or an artifact path, and the acceptance items that prove it.
- uses: what this task relies on. Another task's output: {"source":{"kind":"task","target":{"kind":"local","task":1},"output":"o1"},"purpose":"..."}, with a link to that task. Existing code: {"source":{"kind":"existing","path":"...","symbol":"..."},"purpose":"..."}, checked with code_where or code_outline; code_lsp says who calls it. Never copy a signature: Shadows sends it.
- elements: each table or screen the task builds, changes or deletes: {"id":"E3","revision":2,"action":"create","file":"...","symbol_id":"s1"}, at its latest revision. Never copy columns: Shadows sends the revision.
- elements also pin the flows a task implements, so the executor gets their steps, rules and errors. A flow may sit in any file; a table or screen in a file its kind of part owns.
- mockups: the approved revision of each screen the task builds, with its screen revision and named regions. Say which part of its summary the task owns; never copy the summary, the executor receives it. It opens the mockup's source/ files only for the detail it builds.
- decisions: the accepted decisions the task must follow.
- A secret goes by its name, never its value. One that is missing is the person's to set in Environment.
- a program or library from outside the project that the task depends on: find out while planning what decides the work (whether it checks a certificate, what a flag does by default), and write it as an invariant with its version and where you read it. Shadows' code tools know the project's files only, so an executor would have to stop and find it.
- steps, invariants, forbidden: the order when it matters, what must stay true, what must not change.
- checks: give each acceptance item the command that proves it, and let the item name the symbol or file it is about, since Shadows divides a task along these: {"run":["go","test","./internal/api/..."],"proves":[1,2]}: a program and its arguments, never a shell line. After a later task that uses this one's output, a check runs again only when a file it is about changed: this task's own files, and what its command names. When it also depends on others, name them all in its files ("files":["api/**","config/app.yaml"]). Every check runs together when the plan's last task is done.
