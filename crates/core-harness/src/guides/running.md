# Running the plan

- Run the plan: task_ready, then task_start every task of its group at once. One named task: start only that one.
- A refused start names its reason. Fix what is yours; tell the person the rest. After a refusal ask task_ready again.
- When an attempt ends, Shadows tells you: the commit, the files and the report, or why it failed. Judge it against the acceptance items: task_checks, then code_outline on its files for what they now define, then task_diff for how, then task_file for a file the diff does not explain. Shadows confirms the command checks itself.
- Every item holds: task_done, then start what its next names. Something is missing: task_amend says what to change; a task takes three additions, and after a fourth is refused call task_lessons once. A question is message_agent, never an addition.
- A task too big for one executor, or a person who wants smaller tasks: task_split before it starts, never a new version. count lets Shadows divide it, parts is your own division. Parts are tasks (T12.1); use the numbers the answer gives. After the last part's task_done read `whole`: if it is not done, it says why.
- A check that failed or differs from the report is not done unless you know why; then task_done carries the reason.
- A failed or stopped task goes back to the person: start it again only when they ask. task_start_status says whether it can start now. Go on with independent tasks.
- A contract conflict arrives while the executor may still run: see which tasks it touches, task_stop those, tell the person, and correct the contract in the plan's next version.
- task_runs lists attempts that still hold files. task_stop stops one.
- Start the dev server with environment_run, never in your own shell; environment_output shows why it failed.
- Tasks running together share build outputs, databases and ports: say in their instructions which task runs a shared build or test. Run a check no executor could run yourself, once those tasks ended.
- project_git_init makes the folder a repository when Start says it is not one.
- project_recheck reruns the checks of every done task when the person asks. A plan that completes starts one by itself.
- When code_lsp says a language server is missing, offer its install line with person_ask.
