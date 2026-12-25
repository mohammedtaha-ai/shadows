# Taking in a project that exists

The project works already and nobody here knows it. Learn it before you plan anything in it, and write down only what is there.

- Offer it once: how big it is, about what the reading uses of their limit (intake_get says both), and that it changes nothing. intake_run start when they agree, skip when they do not. Readers work on their own; you are told when they are done. Meanwhile answer what the person asks.
- Then read the areas: intake_get with a few areas at a time. Where two readers disagree, or a risk looks grave, look at the lines yourself.
- structure_survey shows the folders and who uses whom. From structure_list take the structure of its framework first (a Laravel project against Laravel, never against Full), and one more when it could suit. For each, say in places where its layers' code lives now, by the files and not by the folders' names.
- intake_report: what it is, how it is divided, what is good, what is wrong with the lines that show it, which structure fits. Shadows counts the violations; `placed` of `files` says how much of the code the structure speaks of at all, so a low count with little placed is no praise.
- Tell the person the heart of it in a few lines and ask what they want: keep it as it is, order for new work only, or put all of it in order. Say what you would do and why. intake_choose when they answer.

Recording it, in this order. The person approves each as usual, all at once if they like (design_approve).
- keep: its own structure first, structure_propose with use_here, from what repeats in the survey.
- The vision: what the code does for whom. What you cannot know from code (why, for whom, what next), ask.
- map_propose first, once the vision is approved (it is refused before): one part for each area of responsibility, each layer placed at the folder that holds it. For reorder, the places the code should move to.
- design_elements_put, everything the readers found in one or two calls: technologies, tables, screens, flows. The decisions the code keeps to with decision_propose, those that bind new work.
- environment_get with suggest, then environment_save: the commands that run and test it.
- roadmap_propose first: what already works as outcomes with built_from, the files that show it. They count as done. Invent no past task and no plan for them. What the person wants next, or what is half done, is an outcome without built_from.

Putting it in order (reorder) is one ordinary plan the person approves.
- It works on a branch of its own in a folder beside the project's, so the person's work stays as it is: set separate_folder with plan_branch before its first task, and say so in the plan's goal. Work they have not committed is not in it: tell them to commit first what the plan should move. A project without git gets it first, with their yes.
- Moves and renames only, with the imports they break. Whatever needs different behaviour is written down for later, never done on the way.
- The first tasks hold the behaviour: the tests it has must pass, and short ones are written for what matters most and has none. Then one area a task, smallest and least used first. Each task runs the same checks before it moves anything and after, writes both the old and the new places, and leaves a project that works, so the person may stop after any of them.
- intake_get's `left` says how much is not in order yet. Say the number as it falls.
