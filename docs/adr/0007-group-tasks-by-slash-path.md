# 0007. Group tasks by a slash-separated path
- **Status**: Accepted
- **Date**: 2026-12-18
## Context
The owner wants work and personal buckets, each with sub-buckets for projects or themes, for
structure only: nothing is drawn as a tree. Groups must need no setup, and a task may have none.
## Decision
We will store a group as one nullable text column, `tasks.grp` (schema v6), holding a
lower-case path such as `work/projx`. There is no groups table: a group exists while a task
uses it, and parents are implied by the path. A filter for `work` matches `work` and anything
under `work/`, never a name that merely starts with `work`. `coach move <id> <group|none>`
regroups later, and `list`, `plan` and `today` take `--group`.
## Consequences
No setup and no orphan groups, and the v5 to v6 migration is one `ALTER TABLE`. Renaming a
whole group needs an update over its tasks (not built yet), and a typo makes a new group
(`coach groups` shows it). Empty groups cannot exist.
## Alternatives considered
- **A groups table with parent ids**: allows empty and renamable groups, but adds creation
  steps and joins the owner did not ask for.
- **Tags**: flat, so they do not give the folder hierarchy.
