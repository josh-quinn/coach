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
instructions. With the default backend they go through Claude Code under your login. With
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

Set `TOOLS_CONFIG` to use another config root. Tasks live in one SQLite file.

## Develop

```sh
make hooks   # once per clone: checks commit messages, scans pushes for secrets
make check   # everything CI runs
```

See [CONTRIBUTING.md](CONTRIBUTING.md). Decisions are recorded in [docs/adr](docs/adr).
Report security problems as described in [SECURITY.md](SECURITY.md).
