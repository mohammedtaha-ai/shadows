# Task contracts

A contract is the executor's whole brief: what to build and what must stay true, never how. No function bodies.

- files: every file the task touches, with its exact path, its action (read, create, modify, delete) and its purpose in a few words.
- symbols: each function, method or class the task builds: id (s1), path, kind, name, inputs (name, type_name, meaning), returns (type_name, meaning), behavior as short sentences, errors. Configuration and scaffolding have files and no symbols.
- produces: what other tasks may rely on: id (o1), a symbol_id or an artifact path, and the acceptance items that prove it.
- uses: what this task relies on. Another task's output: {"source":{"kind":"task","target":{"kind":"local","task":1},"output":"o1"},"purpose":"..."}, with a link to that task. Existing code: {"source":{"kind":"existing","path":"...","symbol":"..."},"purpose":"..."}, checked with code_where or code_outline; code_lsp says who calls it. Never copy a signature: Shadows sends it. It must be a use the task's layer may make by the project's standards, or one an exception there covers; when the work needs another, ask the person before you write the task.
- elements: each table or screen the task builds, changes or deletes: {"id":"E3","revision":2,"action":"create","file":"...","symbol_id":"s1"}, at its latest revision. Never copy columns: Shadows sends the revision.
- elements also pin the flows a task implements, so the executor gets their steps, rules and errors. A flow may sit in any file; a table or screen in a file its kind of part owns.
- mockups: the approved revision of each screen the task builds, with its screen revision and named regions. Say which part of its summary the task owns; never copy the summary, the executor receives it. It opens the mockup's source/ files only for the detail it builds.
- decisions: the accepted decisions the task must follow.
- A secret goes by its name, never its value. One that is missing is the person's to set in Environment.
- steps, invariants, forbidden: the order when it matters, what must stay true, what must not change.
- checks: give each acceptance item the command that proves it, and let the item name the symbol or file it is about, since Shadows divides a task along these: {"run":["go","test","-v","./internal/api/..."],"proves":[1,2],"shows":["TestRetryMakesOneOrder"],"tests":["internal/api/orders_test.go"]}: a program and its arguments, never a shell line. When the command runs tests, give both: shows, the names that must stand in its output, and tests, the files that hold them. Name tests that fail without the task's work: one that also passes without it proves nothing. A check that only builds or formats has neither. An item no check can prove stays without one: the person sees it named beside the approval.
- work: "repair" when the task mends something broken: its executor shows the fault with a failing check first. Leave it out for everything else, wording and renames included.
- tier: leave it out. Shadows reads how much could go wrong from the task's paths. Give a higher one ("shared", "guarded") only for a danger the paths do not show; a lower one changes nothing.
