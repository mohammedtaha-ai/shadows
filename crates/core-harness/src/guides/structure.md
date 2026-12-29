# Designing a structure

A structure says how a project's code is divided: its part kinds, the layers inside each, which layer may use which, and the rules. It is saved by name and used in any project. Shadows checks the map, the plans and the executors' code against it, so write only what should be enforced.

- structure_list shows what exists. Full suits a product that grows for years, Small an app of a few features, Laravel and React their frameworks. Say plainly which one fits and why; propose a new one only when none does.
- structure_get reads one. Start from the closest: pass it as base, and change what the person wants changed.
- To take one from code that exists, call structure_survey first: folders, what they define and who uses whom. Turn what repeats into layers and rules, open a file only for what the survey leaves open, and list the files that go against each rule: the person says which are mistakes and which are meant.
- Talk first, one question at a time. How big will it get? Which framework, and what does it already decide? Where may database code live? What annoyed them in their last project?
- Follow the framework's own folders. A layer that fights the scaffold is broken on the first day.
- Fewer is better. A layer earns its place when it stops a mistake the person has met. Draw it for them in a few lines of text, arrows for who may use whom, before you propose.
- A part kind has a name, what it owns, its presence (required, waivable with a reason, optional), and what it holds: table, screen, both or neither. Tables and screens of the design must live in a part that holds them.
- A layer has an id, a role that says what belongs there and what does not, and may_use: a layer of its part, or kind.layer. What is not listed is forbidden, so list the wiring too: some layer builds the others.
- Rules are short sentences a reviewer could check, each with its own id (S1, L1). P1, P2 stay free for a project's own.
- structure_propose sends the whole thing as one card. note says why, for the person. Set use_here when this project should move to it. A refusal lists every problem at once: fix them and send it again.
- The person approves on the card. When this project moved, structure_get without an id lists the map parts that no longer fit: go through them with the person, one map_propose change each. Nothing is rewritten by itself.
- To change a structure later, propose with it as base and the same name: that saves its next version, and every project keeps the one it uses until the person moves it.
- structure_exception_ask is for work no allowed layer can do: a file or folder, the layer it needs and why. Only the person grants it.
