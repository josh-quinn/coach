# 0010. Add a planner mode to `coach plan`
- **Status**: Accepted (point 3 superseded by 0012: coach sends the whole transcript, not a resumed session)
- **Date**: 2026-12-18
## Context
`coach plan` sorts every new task into priority, slot, estimate and steps in one automatic call.
The owner wants a second, guided path: pick which tasks to work on, then be interviewed about each
one so it becomes more likely to get done. The design must rest on cited research
([evidence table](../research/adhd-planner-evidence.md)).
## Decision
1. `coach plan` asks "Planner mode or default mode?" at a terminal. Default mode is today's
   behaviour, unchanged. Without a terminal it stays in default mode and does not ask; a
   `--mode default|planner` flag skips the question. A `plan_mode` config key sets the default answer.
2. Planner mode first shows the unplanned tasks as a multi-select (space ticks, Enter confirms)
   using the `inquire` crate. More than 3 ticked asks "Are you sure?" and explains that a short list
   is easier to hold in mind (working memory is limited; 3 is coach's default focus count, not a
   research threshold). The user may continue.
3. coach drives the interview itself, one task and one question per turn, through the chosen backend
   (`claude -p` resumed by session id, or the API with the message history). The interview asks for a
   concrete first action, a time and place cue (an if-then plan), a realistic estimate, the likely
   obstacle and what to do then. The user edits the result before it is saved.
4. Output goes through the same validation and one-transaction save as default mode, with new
   fields for the if-then cue and obstacle plan (schema v7).
5. Prompts live in one reviewed file, with each rule tagged by its evidence-table row number.
## Consequences
Adds the `inquire` crate (needs `cargo deny check` and a reason in its commit). Adds a schema
migration. The interview is tested with a fake client; its quality cannot be tested automatically,
so a manual script and owner review are needed. coach must not present the interview as therapy
or as proven to work.
## Alternatives considered
- **Hand off to interactive `claude` with a skill or agent**: richer chat, but untestable here and
  only works with the claude backend.
- **Hand-rolled space-bar selector or a numbered list**: no new crate, but more code or not what was asked.
