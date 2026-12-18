<div align="center">

# coach

**A calm task coach for the terminal, built for brains that find starting hard.**

Capture a task in a second. Turn it into steps that begin with something you can do in under two minutes.
Pick a few for today. Your data stays in one file on your machine.

[![ci](https://github.com/josh-quinn/coach/actions/workflows/ci.yml/badge.svg)](https://github.com/josh-quinn/coach/actions/workflows/ci.yml)
[![security](https://github.com/josh-quinn/coach/actions/workflows/security.yml/badge.svg)](https://github.com/josh-quinn/coach/actions/workflows/security.yml)
[![sast](https://github.com/josh-quinn/coach/actions/workflows/sast.yml/badge.svg)](https://github.com/josh-quinn/coach/actions/workflows/sast.yml)
![Rust](https://img.shields.io/badge/Rust-2024_edition-DEA584?logo=rust&logoColor=white)
![Platforms](https://img.shields.io/badge/platform-macOS%20%7C%20Linux-informational)
![Local first](https://img.shields.io/badge/data-local%20SQLite-2ea44f)
![Works with Claude Code](https://img.shields.io/badge/works%20with-Claude%20Code-D97757)
[![Conventional Commits](https://img.shields.io/badge/Conventional%20Commits-1.0.0-FE5196?logo=conventionalcommits&logoColor=white)](https://www.conventionalcommits.org)
![Status](https://img.shields.io/badge/status-early%20development-yellow)
![Licence](https://img.shields.io/badge/licence-not%20yet%20chosen-lightgrey)

[Quick start](#quick-start) · [How it works](#how-it-works) · [Privacy](#your-data-and-privacy) · [The research](#what-the-research-does-and-does-not-say) · [Guide](#guide) · [Contribute](#develop)

<br>

<a href="docs/coach-cli-architecture.webm"><img src="docs/coach-cli-architecture-light.svg" alt="coach architecture: the CLI, the SQLite store, the focus picker, and the two Claude backends" width="860"></a>

<sub>How coach is put together (planner mode adds an interview step on top of `plan`). <a href="docs/coach-cli-architecture.webm">Watch it animate (WebM)</a>.</sub>

</div>

> **Status:** early development. coach is a personal project with no release and no licence yet; an app will follow.
> It is a task tool, **not therapy or treatment**, and it makes no claim to treat ADHD or any other condition.

## Why you might like it

| | |
|---|---|
| **Fast capture** | `coach add "call the dentist"` takes as long as typing it. `coach add -i` takes a whole brain-dump, one task per line. |
| **Small first steps** | `coach plan` turns each task into 3 to 7 steps. The first is always tiny, such as "open the banking app". |
| **A guided mode** | Planner mode interviews you about a task, one question at a time, then proposes a plan you can edit: a cue for when to start, a first action, a realistic time, and what to do when something gets in the way. |
| **Today, not everything** | `coach today` shows a few tasks (3 by default), each with its first step. After a rough night it shows fewer. |
| **Kind by design** | A skipped task is information, not failure: say why in one word. coach never scolds. |
| **Private by default** | Check-ins and `today` use no AI and no network. Only `plan` sends anything, and this README says exactly what. |

## How it works

Three short loops. Click a picture to watch the walkthrough (WebM).

<table>
<tr>
<td align="center" width="33%"><a href="docs/flows/flow-capture.webm"><img src="docs/flows/flow-capture.webp" alt="Capture flow: add a task, save it, list it"></a><br><b>1. Capture</b><br><sub><code>coach add</code>, <code>add -i</code>, <code>list</code></sub></td>
<td align="center" width="33%"><a href="docs/flows/flow-plan.webm"><img src="docs/flows/flow-plan.webp" alt="Plan flow: collect tasks, ask Claude, validate, save"></a><br><b>2. Plan</b><br><sub><code>coach plan</code>, then <code>show</code></sub></td>
<td align="center" width="33%"><a href="docs/flows/flow-daily.webm"><img src="docs/flows/flow-daily.webp" alt="Daily flow: morning check-in, today, then done or skip"></a><br><b>3. Daily</b><br><sub><code>morning</code>, <code>today</code>, <code>done</code> / <code>skip</code></sub></td>
</tr>
</table>

The plan loop shown is default mode (one batched request). Planner mode, below, interviews you instead.

## See it

A planner-mode run, then the result. This is condensed from real runs on a test task: the plan is real output, the prompts are shortened, and your questions and plan will differ.

```text
$ coach plan --mode planner
? Which tasks do you want to work on?
  [x] 1  write a thank-you note to a neighbour
  [ ] 2  call the dentist
  space ticks, Enter confirms, Esc cancels

? What is one small thing you could do in under 2 minutes to start the note?
> Probably find a card and a pen.
? What is something that already happens in your day that could be your cue?
> After dinner, at the kitchen table.
? How many minutes do you think the whole note will take?
> About 15 minutes.
? What is most likely to get in the way?
> I might get distracted by my phone.

1  P2  after  ~20 min  Find a card and a pen.
planned 1 task, about 20 min in all

$ coach show 1
1  write a thank-you note to a neighbour
slot: after
priority: P2
estimate: ~20 min

1. Find a card and a pen.
2. Write the neighbour's name and one thing you are thankful for.
3. Add a sentence or two about what it meant to you.
4. Sign your name and read the note through once.
5. Put the card in an envelope and write the neighbour's name on it.
6. Leave the card by the front door so it is ready to deliver.

if-then: If I finish dinner at the kitchen table tomorrow evening, then I find a card and a pen.
if it goes wrong: If my phone distracts me, then I put it in another room and go back to the card.
```

## Quick start

You need a Rust toolchain (the version is pinned in `rust-toolchain.toml`) and [Claude Code](https://claude.com/claude-code), logged in once by running `claude`. coach uses your Claude login, so there is no API key and no separate bill.

```sh
git clone git@github.com:josh-quinn/coach.git && cd coach
make install              # builds a release binary into ~/.cargo/bin
coach add -i              # type a few tasks, one per line; a blank line ends it
coach plan                # choose planner mode (p) or default mode (d)
coach morning             # a check-in that takes under a minute
coach today               # your few tasks, each with its first step
```

Run `make install` again after you update the code, and `make uninstall` to remove it. Tagged releases are private GitHub
Releases with macOS (arm64) and Linux (x86_64) binaries and a `SHA256SUMS` file; [RELEASING.md](RELEASING.md) shows how to verify one.

## A typical day

| When | Command | What happens |
|---|---|---|
| Any time | `coach add "buy milk"` | Saved. Add `--group work/projx` to file it. |
| Evening | `coach plan` | Claude splits new tasks into small steps, or planner mode interviews you about the ones you pick. |
| Morning | `coach morning` | Sleep, energy and mood, 1 to 5. Under a minute. |
| Morning | `coach today` | A few tasks with first steps. Fewer on a low-energy day. |
| Done | `coach done 3 --took 25` | Finished. The minutes help `today` learn how long things take you. |
| Stuck | `coach skip 3 frozen` | Set aside with a reason: `frozen`, `cant-start`, `distracted`, `low-energy`, `no-time` or `other`. |

`coach --help` prints the full guide, and `coach <command> --help` helps with one command. Plain `coach` does the same.

## Your data and privacy

| | Where it goes |
|---|---|
| Tasks, plans, check-ins, skip reasons | One SQLite file on your machine (`db_path` in the config). Never sent anywhere by coach itself. |
| `coach add`, `list`, `done`, `skip`, `morning`, `today`, `show` | Fully offline. No AI. |
| `coach plan`, default mode | Task ids and task text go to Anthropic through Claude Code. Nothing else. |
| `coach plan`, planner mode | The same, plus your answers to the interview questions, resent with each turn. |
| API key | Only with `backend: api`, read from `ANTHROPIC_API_KEY`, never written to disk or printed. |

The `claude` child process starts in an empty temporary folder and sees no `ANTHROPIC_*` environment variable.
More in [Privacy](#privacy) in the guide below. Report security problems as described in [SECURITY.md](SECURITY.md).

## What the research does and does not say

Planner mode borrows ideas that have research behind them, and the limits are written down next to each one.

- **If-then plans** ("If it is 7pm, then I open the bank app") improved goal attainment in a large meta-analysis of the general population (94 tests, d = .65), and helped **children** with ADHD on lab tasks. **No study of if-then plans for adults with ADHD in daily life was found.**
- **Planning and organising skills** helped in two randomised trials of adults with ADHD (Safren 2010, Solanto 2010). Those tested whole clinician-led therapy programmes, not any one technique, and not software.
- **Coaching** has small studies, mostly college students with human coaches. coach cannot claim an AI interview works as well.
- **"Keep the list short"** rests on working memory being limited in ADHD. The number 3 is coach's default, **not** a research threshold, and coach lets you go past it.
- **Tiny first steps and step-splitting** are a design choice. No ADHD study of first-step size was found.

Every rule the interview follows is tagged with the evidence row behind it, or marked as a design choice, in
[`src/planner_prompts.rs`](src/planner_prompts.rs), and the sources are in [References](#references) and the
[evidence table](docs/research/adhd-planner-evidence.md). The author approved the wording; no clinician or researcher has reviewed it.

## What coach is not

- Not therapy, treatment or medical advice, and not proven to help you. It is a tool you can try and drop.
- Not a cloud service. There is no account, no sync and no analytics.
- Not finished. The live Anthropic API backend (`backend: api`) has only been tested against a local stub, never the real API. The default `claude` backend has been run for real.

## Guide

The details behind each command.

### Colour

On a terminal, coach colours its output with your terminal's own 16-colour theme: teal
headings, bold green commands, bold yellow task ids and dim blue details. Red appears only
on the `coach:` prefix of a real error, never on tasks, skips or notes.

Colour is off in pipes and files, so scripts see plain text. `--color auto|always|never`
chooses (default `auto`; put it before `add`, since words after `add` are task text).
`NO_COLOR` set to anything non-empty turns colour off. `CLICOLOR_FORCE` set to anything
except `0` turns it on even in a pipe. `TERM=dumb` turns off `auto`. With colour on or
off the words and spacing are the same.

### Planning

`coach plan [--group PATH]` sends your open tasks that have no plan yet to Claude in one request, oldest
first and at most 25 per run. For each task it stores a priority (1 to 3, 1 is most
important), a slot (`work`, `after` or `weekend`), a time estimate and 3 to 7 small steps.
The first step is tiny, such as "open the banking app". `coach show <id>` prints them.

By default `plan` runs the `claude` command (Claude Code) headless, so it works under your
Claude login and needs no API key. Install Claude Code and log in once by running `claude`.
There is no API bill. A `plan` run is one call and uses your subscription's usage. It starts
in an empty temporary folder, so none of your projects' instructions or hooks load, and it
sees no `ANTHROPIC_*` environment variable at all (no key, token, base URL, custom headers or
model override from your shell).

To call the Claude API instead, set `backend: api` in the config and put an Anthropic API
key in the `ANTHROPIC_API_KEY` environment variable. coach reads it from there only. It
never writes the key to the config file or the database, and never prints it. Without a
key, `plan` stops before it makes any network call. coach never switches between the two
backends by itself.

At a terminal, `plan` first asks "Planner mode or default mode?" (type `p` or `d`; Enter takes
the `plan_mode` setting; Ctrl-D takes default mode). Default mode is everything described above.
Planner mode is designed in [ADR 0010](docs/adr/0010-add-a-planner-mode-to-plan.md) and
[ADR 0012](docs/adr/0012-send-the-whole-transcript-on-every-interview-turn.md). It shows your tasks
without a plan as a list (space ticks, Enter confirms, Esc cancels). If you tick more than 3, it
asks "Are you sure?" and explains that working memory is limited and that 3 is coach's default, not
a research threshold; you can keep going. Then, for each ticked task, coach asks up to 5 short
questions, one at a time: a first action small enough to start in under 2 minutes, when and where
you could do it, how long it will really take, and what is likely to get in the way. It then
proposes a plan with an if-then cue ("If it is 7pm, then I open the bank app"), a plan for the
obstacle, 3 to 7 steps, an estimate and a priority. You can save it, edit any part (the same checks
as default mode apply), skip the task, or stop; each task is saved as soon as you confirm it, and
`coach show` prints the cue and the obstacle plan. Esc at a question stops the run, and what you
saved stays saved. It needs a terminal. The questions are a task-planning aid. They are not therapy,
and nothing here shows the method works for you; see the References for what the research does and
does not cover.

All the wording that steers the interview, and the note shown before "Are you sure?", is in one file,
[`src/planner_prompts.rs`](src/planner_prompts.rs). Each rule ends with a tag: `[row N]` names the row of
the [evidence table](docs/research/adhd-planner-evidence.md) behind it, and `[design choice]` means no
research supports it (rows 5 and 8 of the table are design choices too, and no study of if-then plans for
adults with ADHD in daily life was found). A test checks that every rule has a tag and that every row it
names exists. The owner approved the wording on 2026-12-18. No clinician or researcher has reviewed it. `--mode default` or `--mode planner`
skips the question. Without a terminal (a pipe or a script) `plan` runs default mode and never asks.

If a reply fails coach's checks, or the call fails, no task changes and you can run `plan`
again. Tasks you added after a run wait for the next one.

### Morning check-in

`coach morning` asks three questions, each answered with a whole number from 1 to 5: sleep
last night, energy now and mood now. Then it offers a one-line note on how yesterday went and
five optional yes/no taps (food, rest, exercise, enjoyment, socialising). Press Enter to skip
any optional question. It saves one row and replies with a kind line and, at most, one gentle
suggestion. Answers are read from standard input, so `printf '4\n3\n4\n\n' | coach morning`
works too.

A wrong answer is asked again, up to three times. If the numbers are still missing, coach
exits with status 2 and saves nothing. Every check-in is kept with its time. coach is a task
tool, not therapy or treatment.

### Today's focus

`coach today [--group PATH]` shows the few tasks to start with today, 3 by default, each with its first
step and its estimate. It is a fixed rule with no AI and no network, so the same data gives
the same answer. In plain words:

- Only tasks that `coach plan` has planned are considered. Tasks not planned yet are never
  picked, and a line tells you how many are waiting.
- `weekend` tasks show on Saturday and Sunday, `work` tasks on Monday to Friday, and `after`
  tasks any day.
- The most important come first (priority 1), then the smaller ones, then the older ones.
- After a low-energy or low-sleep check-in (2 or less), you get at most 2 tasks and the
  smaller ones come first. After three low-energy check-in days, with no more
  finished tasks than skips over the last week (none at all counts), you get 1 task and a kind note. The count never goes
  above `focus_count`.
- With no check-in yet today, you still get your tasks and one line pointing to
  `coach morning`.
- If at least 3 tasks finished in the last 14 days have an estimate and `--took` minutes,
  an estimate that is usually off by a quarter or more shows how long you often need.
- If the same skip reason came up at least twice in the last 14 days, one line of advice
  for that reason is added. At most 3 notes are shown.

With nothing planned for today, it says how to add and plan tasks. `today` always exits 0
unless something is really wrong, such as a bad config value.

### Privacy

Check-in answers stay on this machine, in the same SQLite file as your tasks. The check-in
and `today` use no AI and no network.

When `plan` runs, each task's id and text are sent to Anthropic, together with coach's
instructions. In planner mode your answers to the interview questions are sent too, and the
whole conversation about a task is sent again on each turn. With the default backend they go through Claude Code under your login. With
`backend: api` they go straight to the API. Nothing else is sent: no names, emails, file paths or settings. Every other
command works offline and sends nothing.

### Config

The first run creates `~/.config/jq-tools/coach/config.yaml`. coach never rewrites it. A key
that is missing takes its default.

| Key | Default | Meaning |
|---|---|---|
| `db_path` | `~/development/coach/coach.db` | where tasks are stored |
| `model` | `claude-sonnet-5-5` | the Claude model `plan` uses (both backends) |
| `effort` | `medium` | how much the model thinks: `low`, `medium`, `high`, `xhigh` or `max` |
| `backend` | `claude` | how `plan` reaches Claude: `claude` runs the Claude Code CLI under your login, `api` calls the API with `ANTHROPIC_API_KEY`. Checked only when `plan` runs |
| `claude_command` | `claude` | the Claude Code command the `claude` backend runs |
| `api_url` | `https://api.anthropic.com` | the API address; plain `http` is allowed only for `127.0.0.1` or `localhost` |
| `utc_offset_minutes` | `0` | minutes added to UTC for the day `today` uses and the times `list` shows, -720 to 840. Ireland: `0` in winter, `60` in summer. Change it by hand when the clocks change |
| `focus_count` | `3` | the most tasks `today` shows, 1 to 5 |
| `plan_mode` | `default` | the answer `plan` suggests when it asks planner mode or default mode: `default` or `planner`. see Planning |

Set `TOOLS_CONFIG` to use another config root. Tasks live in one SQLite file.

## References

Research behind the planned planner mode ([ADR 0010](docs/adr/0010-add-a-planner-mode-to-plan.md),
[evidence table](docs/research/adhd-planner-evidence.md)). coach is a task tool, not a treatment, and
makes no claim that it helps with ADHD. Each note reflects the paper's abstract; full texts were not
read, and the evidence table lists the figures that remain unverified.

- Gollwitzer & Sheeran (2006), [Implementation intentions and goal achievement](https://doi.org/10.1016/S0065-2601(06)38002-1). Meta-analysis of 94 tests: if-then plans raised goal attainment (d = .65). General population, not ADHD-specific.
- Gawrilow & Gollwitzer (2008), [Implementation intentions facilitate response inhibition in children with ADHD](https://doi.org/10.1007/s10608-007-9150-1). Two lab studies with children; not adults, not daily tasks.
- Gawrilow, Gollwitzer & Oettingen (2011), [If-then plans benefit executive functions in children with ADHD](https://doi.org/10.1521/jscp.2011.30.6.616). Two studies with children on a shifting task and maths problems.
- Altgassen et al. (2026), [Episodic future thinking and everyday prospective memory in adults with ADHD](https://pubmed.ncbi.nlm.nih.gov/41684048/). Imagining an action helped adults follow through, but not once verbal ability was controlled; this is not an if-then plan.
- Safren et al. (2010), [CBT vs relaxation for medication-treated adults with ADHD](https://pubmed.ncbi.nlm.nih.gov/20736471/). RCT of 86 adults; a clinician-led therapy package, not any single technique.
- Solanto et al. (2010), [Efficacy of meta-cognitive therapy for adult ADHD](https://pubmed.ncbi.nlm.nih.gov/20231319/). RCT of 88 adults; group therapy on time management, organisation and planning; a whole programme, not step-splitting alone.
- Van der Oord et al. (2020), [Cognitive behavioral planning intervention for college students with ADHD](https://pubmed.ncbi.nlm.nih.gov/29998770/). RCT of 58 students; one modest effect (inattention), other gains in both groups.
- Field et al. (2013), [Assessing the impact of ADHD coaching services on university students' learning skills, self-regulation, and well-being](https://eric.ed.gov/?id=EJ1026813). Randomised, students, human coaches, self-report scales.
- Prevatt & Yelland (2015), [An empirical evaluation of ADHD coaching in college students](https://pubmed.ncbi.nlm.nih.gov/23509112/). 148 students, not randomised, novice human coaches; the authors call for a randomised trial.
- Cowan (2001), [The magical number 4 in short-term memory](https://doi.org/10.1017/S0140525X01003922). Proposes a capacity limit of about 4 items; the figure is debated and not specific to ADHD.
- Kasper, Alderson & Hudec (2012), [Working memory deficits in children with ADHD](https://pubmed.ncbi.nlm.nih.gov/22917740/). Meta-analysis: large deficits in children.
- Alderson et al. (2013), [ADHD and working memory in adults](https://pubmed.ncbi.nlm.nih.gov/23688211/). Meta-analysis of 38 studies: moderate deficits that persist in adults. Group differences only; it does not test list length.
- Sonuga-Barke (2003), [The dual pathway model of AD/HD](https://pubmed.ncbi.nlm.nih.gov/14624804/). A theory that delay aversion and executive dysfunction are separate routes; theory, not a trial.
- Sjöwall et al. (2013), [Multiple deficits in ADHD](https://pubmed.ncbi.nlm.nih.gov/23061803/). 102 children with ADHD did not differ from controls on delay aversion, so the theory has mixed support.
- Noreika, Falter & Rubia (2013), [Timing deficits in ADHD](https://pubmed.ncbi.nlm.nih.gov/23022430/). Review of lab timing tasks; it does not measure how long chores take.

No study was found on task breakdown or first-step size in ADHD, or on if-then plans for adults in daily life.

## Develop

```sh
make hooks   # once per clone: checks commit messages, scans pushes for secrets
make check   # everything CI runs
```

Small, tested, Conventional-Commit changes; see [CONTRIBUTING.md](CONTRIBUTING.md). Decisions are recorded in [docs/adr](docs/adr).
