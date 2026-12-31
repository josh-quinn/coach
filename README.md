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
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

[Quick start](#quick-start) · [How it works](#how-it-works) · [Privacy](#privacy) · [Research](#the-research-in-short) · [Full guide](docs/GUIDE.md) · [Sources](#references)

<br>

<a href="docs/coach-cli-architecture.webm"><img src="docs/coach-cli-architecture-light.svg" alt="coach architecture: the CLI, the SQLite store, the focus picker, and the two Claude backends" width="860"></a>

<sub>How coach is put together (planner mode adds an interview step on top of `plan`). <a href="docs/coach-cli-architecture.webm">Full-size video (WebM)</a>.</sub>

</div>

> **Status:** early development. coach is a personal project with no release yet, licensed under [Apache-2.0](LICENSE); an app will follow.
> It is a task tool, **not therapy or treatment**, and it makes no claim to treat ADHD or any other condition.

## Quick start

Needs Rust (pinned in `rust-toolchain.toml`) and [Claude Code](https://claude.com/claude-code), logged in once with `claude`. No API key.

```sh
git clone git@github.com:josh-quinn/coach.git && cd coach
make install       # puts `coach` in ~/.cargo/bin
coach add -i       # type tasks, one per line, blank line to finish
coach plan         # tiny first steps for each task
coach morning      # 3 quick questions, under a minute
coach today        # your few tasks for today
```

`coach --help` shows everything. `coach <command> --help` shows one command.

## How it works

Three loops. Click a picture for the full-size video.

### 1. Capture

Get it out of your head in a second.

[![Capture: add a task, save it, list it](docs/flows/flow-capture.animated.svg)](docs/flows/flow-capture.webm)

```sh
coach add "call the dentist"
coach add -i                      # many at once
coach add -g work/invoices "send invoice"
```

### 2. Plan

Claude splits each task into 3 to 7 steps. The first is tiny, like "open the banking app". Choose default mode (one batched request) or planner mode (an interview).

[![Plan: choose a mode, then a batched request or an interview, validate, save](docs/flows/flow-plan.animated.svg)](docs/flows/flow-plan.webm)

```sh
coach plan             # default mode, or planner mode (an interview)
coach show 1           # steps, estimate, if-then cue
```

A bad reply changes nothing. Run `plan` again.

### 3. Daily

Check in, see a few tasks, finish or set one aside.

[![Daily: morning check-in, today, then done or skip](docs/flows/flow-daily.animated.svg)](docs/flows/flow-daily.webm)

```sh
coach morning          # sleep, energy, mood (1 to 5)
coach today            # 3 tasks by default, fewer on a rough day
coach done 3 --took 25
coach skip 3 frozen    # a skip is information, not failure
```

Skip reasons: `frozen`, `cant-start`, `distracted`, `low-energy`, `no-time`, `other`.

<details>
<summary>Real output from all three flows</summary>

Run with the real binary on a throwaway database and four made-up tasks. The plan step made one real call to Claude. Colour was off. Your plans will differ.

```text
$ coach add "call the dentist"
added 1

$ coach add -g home "buy milk"
added 2

$ coach add -i      # three lines typed: two tasks, then a blank line
added 3
added 4
saved 2 tasks

$ coach list
2  Fri 18 Dec 22:21  home        buy milk
4  Fri 18 Dec 22:21  work/projx  write the report
1  Fri 18 Dec 22:21  -           call the dentist
3  Fri 18 Dec 22:21  -           send the invoice

$ coach plan --mode default   # one real call to Claude
1  P2  work  ~20 min  Find the dentist's phone number on your phone.
2  P3  after  ~30 min  Open your notes app and type "milk".
3  P1  work  ~30 min  Open the invoice file or your invoicing tool.
4  P1  work  ~120 min  Open a blank document and name the file.
planned 4 tasks, about 200 min in all

$ coach show 1
1  call the dentist
slot: work
priority: P2
estimate: ~20 min

1. Find the dentist's phone number on your phone.
2. Pick two or three days that could work for a visit.
3. Check your calendar for those days.
4. Call the office and ask for the next open time.
5. Put the appointment in your calendar.

$ coach morning     # answered 4, 3, 4, then Enter to skip the rest
Sleep last night, 1-5?
Energy now, 1-5?
Mood now, 1-5?
How did yesterday go? (one line, Enter to skip)
Self-care check, optional. Press Enter to skip any.
Food?
Rest?
Exercise?
Enjoyment?
Socialising?

Thanks for checking in.
Whatever you get done today counts.
Saved. See your tasks with coach list.

$ coach today
Today's focus (3)

3  send the invoice
  first step: Open the invoice file or your invoicing tool.
  ~30 min

4  write the report
  first step: Open a blank document and name the file.
  ~120 min

1  call the dentist
  first step: Find the dentist's phone number on your phone.
  ~20 min

$ coach done 1 --took 15
done 1

$ coach skip 2 frozen
skipped 2

$ coach list
4  Fri 18 Dec 22:21  work/projx  write the report
3  Fri 18 Dec 22:21  -           send the invoice
```
</details>

## Planner mode

An interview instead of a batch. Pick tasks, answer up to 5 short questions each, then edit the plan it proposes: a cue for when to start, tiny first step, realistic time, and what to do if something gets in the way.

<details>
<summary>See a real run (condensed)</summary>

```text
$ coach plan --mode planner
? Which tasks do you want to work on?
  [x] 1  write a thank-you note to a neighbour
? What is one small thing you could do in under 2 minutes to start the note?
> Probably find a card and a pen.
? What is something that already happens in your day that could be your cue?
> After dinner, at the kitchen table.

$ coach show 1
1  write a thank-you note to a neighbour   P2  after  ~20 min
1. Find a card and a pen.
2. Write the neighbour's name and one thing you are thankful for.
...
if-then: If I finish dinner at the kitchen table tomorrow evening, then I find a card and a pen.
if it goes wrong: If my phone distracts me, then I put it in another room and go back to the card.
```

Condensed from real runs on a test task: the plan is real output, the prompts are shortened.
</details>

## Privacy

| Command | Leaves your machine? |
|---|---|
| `add`, `list`, `show`, `done`, `skip`, `morning`, `today` | No. Offline, no AI. |
| `plan` (default mode) | Task ids and text go to Anthropic through Claude Code. |
| `plan` (planner mode) | The same, plus your interview answers. |

Your data is one SQLite file, readable only by you. No account, no sync, no analytics. Security reports: [SECURITY.md](SECURITY.md).

## The research, in short

- If-then plans work in the general population and for **children** with ADHD. **No adult daily-life study was found.**
- Planning skills helped adults with ADHD in clinician-led therapy programmes, not in software.
- "3 tasks" is coach's default, **not** a research threshold.
- Tiny first steps are a design choice. No ADHD study of step size was found.

Details and limits: [evidence table](docs/research/adhd-planner-evidence.md), [References](#references) below.

## What coach is not

- Not therapy, treatment or medical advice. Try it, drop it if it doesn't help.
- Not a cloud service.
- Not finished. The `api` backend is tested only against a stub; the default `claude` backend has run for real.

## More

[Full guide](docs/GUIDE.md) (colour, planning, check-in, today's rules, config) · [Contributing](CONTRIBUTING.md) · [Releasing](RELEASING.md) · [Decisions (ADRs)](docs/adr)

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
