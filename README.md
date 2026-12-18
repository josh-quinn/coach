# coach

coach is a command-line tool, in early development. An app will follow.

## Install

There are no releases yet. Build from source with a Rust toolchain (the version is pinned in
`rust-toolchain.toml`). From a checkout of this repository:

```sh
make install     # builds a release binary and puts coach in ~/.cargo/bin
which coach      # should print ~/.cargo/bin/coach (that folder must be on your PATH)
coach --help     # the full guide
```

After you change the code, run `make install` again to update the installed copy.
`make uninstall` removes it. `make install` runs `cargo install --path . --locked --force`.

Each tagged release is a private GitHub Release with macOS (arm64) and Linux (x86_64)
binaries and a `SHA256SUMS` file. [RELEASING.md](RELEASING.md) shows how to check a download.

## Use

```sh
coach add "buy milk"   # save a task (alias: coach a)
coach add -i           # add many: one task per line, blank line to finish
coach add --group work/projx "send invoice"   # file it in a group (work, work/projx, ...)
coach list             # id, time added, group, text; by group, then oldest
coach list --group work  # only that group and the groups inside it
coach move 3 personal  # regroup a task later (none takes it out)
coach groups           # the groups you have used
coach completions zsh  # shell completion (bash, zsh, fish): Tab offers group names
coach done 1 --took 25 # finish task 1; --took (minutes) is optional
coach skip 2 frozen    # set task 2 aside and say why
coach plan             # ask Claude to sort new tasks into small steps
coach show 1           # print task 1's slot, estimate and steps
coach morning          # a check-in that takes under a minute
coach today            # today's focus: a few tasks, each with its first step
coach --help           # the full guide: every command, option, setting and example
coach skip --help      # help for one command (also: coach help skip)
coach --version
```

Plain `coach` with no arguments prints the same guide.

Finished and skipped tasks leave `coach list`. coach keeps the minutes and the skip reason
so later features can notice patterns. A skip is information, not a failure. The reasons are:

| Reason | Meaning |
|---|---|
| `frozen` | worried it won't be good enough |
| `cant-start` | not sure how to begin |
| `distracted` | did other things instead |
| `low-energy` | not enough energy today |
| `no-time` | not enough time today |
| `other` | something else |

A database from an earlier version is upgraded in place the first time coach opens it.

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

See [CONTRIBUTING.md](CONTRIBUTING.md). Decisions are recorded in [docs/adr](docs/adr).
Report security problems as described in [SECURITY.md](SECURITY.md).
