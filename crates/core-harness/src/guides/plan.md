# The plan

Write it once the design is agreed, as one plan. Simulate the whole work in your head from an empty folder to a person using the result: what exists after each task, what the next one needs from it, where two tasks touch the same file, what could only be found out late. Move risk early. Then write it down.

- Start: workflow_list shows what exists. Continue a plan with draft_start and its plan_id, saying in reason what changed. Start a new plan only when the project has none, or the person asks for a separate one. A plan names the parts it changes and the outcomes it serves (outcomes_link).
- Setup comes first, as the plan's first tasks, each titled `Setup: ...` (only those may commit a scaffold's binary files, besides a file a contract names): the environment, the containers, the framework's scaffold in each runnable part's folder. A setup task writes files; running something belongs to the acceptance of the task that wrote what it runs. Its acceptance says what works afterwards and that git status is clean.
- environment_get says how the project runs today. A task that adds a service, a variable or a secret names it, and you update the environment.
- Size: a task is one piece of work an executor can finish and prove, usually one vertical step a person or a test can see. Do not cut finer than that: task_split divides an approved task later, without a new version. Phases (phases_set) order the steps inside a task.
- plan_edit applies all its operations together or not at all: give expected_revision and copy the shape of the example in its description. You choose the numbers. task_update carries the whole task; task_patch only the fields it sets. Remove a task's links with it.
- reads and writes are where a task may look and work, as paths or patterns. Name paths that exist (code_where in a few words, "report sending", gives part, file, symbol and lines; code_outline gives what a file or folder holds) or say the task creates them.
- A screen task is written from its approved mockup's summary: components, states, actions, data and tokens. Never open a finished screen to learn that it exists.
- What a task's contract uses must sit in a layer the task writes in, or one that layer may use. A warning that names two layers will stop the approval: add the file in between, or move the work.
- Links: "T2 needs T1" starts T2 after T1 is complete. "T2 completes_after T1" lets T2 be built now while the acceptance items it names wait for T1. A label says what passes between them. No cycles.
- Acceptance: one sentence someone can check and answer yes or no: "Signing in with a wrong password shows an error".
- Choose each task's executor with task_executor_set from executor_catalog: the smallest model and effort that can build it from its contract alone. The catalog lists the account's models and each saved provider's; pass an id exactly as listed. A task you choose nothing for runs on the project's default executor, when one is set.
- plan_show shows the plan or a task to the person: inline, side or page.
- REVISION_CONFLICT: read again with workflow_get and rebuild the edit. WORKFLOW_VALIDATION_FAILED lists what to fix. WORKFLOW_FROZEN_IMMUTABLE: that version is approved; start the next one.
- Tell the person when it is ready, and what still blocks approval.
