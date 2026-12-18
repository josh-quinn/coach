# 0005. Pick the daily focus with a fixed rule

- **Status**: Accepted
- **Date**: 2026-12-11
- **Spec**: "Recommended MVP", "Design inputs" and the 2026-12-11 "Today" decision in `.claude/progress.md`

## Context

`coach today` must choose a few tasks each morning from recent check-ins, skips and actual
minutes. The owner has ADHD and reads it every day, so the output has to be the same for
the same data, explainable in a sentence, and kind. The earlier plan let Claude word the
suggestions. That adds a network call, a cost and a source of surprise to the one command
read every morning.

"Today" also needs a definition. The owner is in Ireland, where local time is UTC in winter
and UTC+1 in summer. Task and check-in times are stored as unix seconds.

## Decision

We will pick the focus with a small deterministic rule in a pure function, `pick`. It
reads only its input: today's check-in, the check-ins and closed tasks of the last 14 days,
and the open planned tasks. A thin function gathers that input from the database. No
network and no model are involved, and `coach today` works with no API key.

The rule:

- Only open tasks that `plan` has planned are eligible. `weekend` tasks run on Saturday and
  Sunday, `work` tasks Monday to Friday, `after` tasks any day.
- Order by priority, then smaller estimate, then older id. On a light day order by smaller
  estimate first, then priority.
- The count starts at config `focus_count` (default 3) and is never raised. If the last three
  check-in days all had energy 2 or less and, in the last 7 days, skips are at least
  completions, the count is 1 and a kind note is added. Otherwise, if today's check-in has
  energy or sleep of 2 or less, the count is at most 2.
- If at least 3 tasks done in the last 14 days have an estimate and actual minutes, the
  estimate shows the owner's usual minutes (median of actual over estimate) when that differs
  by a quarter or more.
- The most frequent skip reason of the last 14 days, seen at least twice, adds one line from
  a fixed table. At most three notes are shown.

We will define "today" as the unix time shifted by config `utc_offset_minutes` (default 0,
range -720 to 840), divided into days of 86400 seconds. The weekday comes from the day
number, with day 0 as Thursday 1970-01-01, so no time crate is needed. The owner changes the
offset by hand when the clocks change. Bad values for `focus_count` or `utc_offset_minutes`
are an error only when `today` runs.

We will add `tasks.closed_at` in schema version 5, set by `done` and `skip`. Rows closed
before the upgrade stay NULL and are ignored by anything that looks at a time window.

We will not build Claude-worded suggestions. The wording is a fixed table.

This supersedes no earlier decision.

## Consequences

- The same data gives the same focus, and each rule has a test.
- Estimates for tasks closed before version 5 never feed the calibration or the skip hint.
  They age out of the 14-day window within two weeks of use.
- Twice a year the owner edits `utc_offset_minutes`. Until then the day changes an hour
  early or late.
- The fixed wording cannot adapt to the owner's own words. The rule can change later in one
  place, and a model-worded layer could be added on top without changing the rule.
- A day with three low-energy check-ins and no completions gives a one-task day even before
  any task is skipped. This is intended.

## Alternatives considered

- **Claude words the suggestions**: nicer prose, but a network call and a cost on the
  command read every morning, and output that changes between runs.
- **A time crate for local time**: automatic summer time, but a new dependency for one
  integer of configuration.
- **Local time from the system**: the same, with platform differences and tests that depend
  on the machine's time zone.
- **A dated column per check-in or task**: a day column avoids the offset at read time, but
  fixes the offset the owner had when the row was written.
