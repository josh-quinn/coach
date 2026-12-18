//! `coach add -i`: add many tasks in one sitting, one per line.
use crate::store::{Store, normalize_group};
use crate::style::Style;
use rustyline::completion::{Completer, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Context, Helper};
use std::io::{BufRead, Write};

const HINT: &str = "One task per line. A blank line (or Ctrl-D) finishes.";
const PROMPT: &str = "add> ";

/// Where the lines come from: a plain reader (pipes and tests) or a terminal editor.
trait Lines {
    /// Returns the next line, or `None` at the end of input.
    fn read(&mut self, prompt: &str, out: &mut dyn Write) -> Result<Option<String>, String>;
    /// Called with each group a task was filed in, so a terminal can offer it next time.
    fn learn(&mut self, _group: &str) {}
}

struct Plain<R> {
    input: R,
    show_prompt: bool,
}

impl<R: BufRead> Lines for Plain<R> {
    fn read(&mut self, prompt: &str, out: &mut dyn Write) -> Result<Option<String>, String> {
        let io_err = |e: std::io::Error| format!("could not read or write: {e}");
        if self.show_prompt {
            write!(out, "{prompt}").map_err(io_err)?;
            out.flush().map_err(io_err)?;
        }
        let mut line = String::new();
        match self.input.read_line(&mut line).map_err(io_err)? {
            0 => Ok(None),
            _ => Ok(Some(line)),
        }
    }
}

/// Reads tasks until a blank line or end of input, saving each as it is typed.
/// Prompts are only shown when `prompts` is true (a person at a terminal), so piped
/// input produces the same output as repeated `coach add`. A line that starts with
/// `@path` is filed in that group; the others go in `group`.
pub fn run(
    store: &Store,
    input: &mut impl BufRead,
    out: &mut impl Write,
    style: &Style,
    prompts: bool,
    group: Option<&str>,
) -> Result<(), String> {
    let source = Plain {
        input,
        show_prompt: prompts,
    };
    session(source, store, out, style, group, prompts)
}

/// The same session at a terminal, with line editing and Tab completion of `@group` names.
pub fn run_terminal(
    store: &Store,
    out: &mut impl Write,
    style: &Style,
    group: Option<&str>,
) -> Result<(), String> {
    let fail = |e: rustyline::error::ReadlineError| format!("could not read the terminal: {e}");
    let known = store.groups()?.into_iter().map(|(path, _)| path).collect();
    let mut editor =
        rustyline::Editor::<GroupHelper, rustyline::history::DefaultHistory>::with_config(
            rustyline::Config::builder()
                .completion_type(rustyline::CompletionType::List)
                .auto_add_history(false)
                .build(),
        )
        .map_err(fail)?;
    editor.set_helper(Some(GroupHelper { groups: known }));
    session(Terminal { editor, fail }, store, out, style, group, true)
}

struct Terminal<F> {
    editor: rustyline::Editor<GroupHelper, rustyline::history::DefaultHistory>,
    fail: F,
}

impl<F: Fn(rustyline::error::ReadlineError) -> String> Lines for Terminal<F> {
    fn read(&mut self, prompt: &str, _out: &mut dyn Write) -> Result<Option<String>, String> {
        use rustyline::error::ReadlineError::{Eof, Interrupted};
        match self.editor.readline(prompt) {
            Ok(line) => Ok(Some(line)),
            // Ctrl-D and Ctrl-C both finish; what was typed so far is already saved.
            Err(Eof | Interrupted) => Ok(None),
            Err(e) => Err((self.fail)(e)),
        }
    }

    fn learn(&mut self, group: &str) {
        if let Some(helper) = self.editor.helper_mut() {
            helper.learn(group);
        }
    }
}

/// Offers group names after a leading `@`.
struct GroupHelper {
    groups: Vec<String>,
}

impl GroupHelper {
    fn learn(&mut self, group: &str) {
        let mut path = String::new();
        for part in group.split('/') {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(part);
            if !self.groups.contains(&path) {
                self.groups.push(path.clone());
            }
        }
        self.groups.sort();
    }
}

/// Completes `@wo` to the groups that start with `wo`. A single match gets a space after it,
/// ready for the task text. Only the first word of the line completes.
fn complete_group(groups: &[String], line: &str, pos: usize) -> Vec<Pair> {
    let Some(head) = line.get(..pos) else {
        return Vec::new();
    };
    let Some(typed) = head.strip_prefix('@') else {
        return Vec::new();
    };
    if typed.contains(char::is_whitespace) {
        return Vec::new();
    }
    let typed = typed.to_lowercase();
    let mut found: Vec<Pair> = groups
        .iter()
        .filter(|g| g.starts_with(&typed))
        .map(|g| Pair {
            display: g.clone(),
            replacement: format!("@{g}"),
        })
        .collect();
    if let [only] = found.as_mut_slice() {
        only.replacement.push(' ');
    }
    found
}

impl Completer for GroupHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        Ok((0, complete_group(&self.groups, line, pos)))
    }
}
impl Hinter for GroupHelper {
    type Hint = String;
}
impl Highlighter for GroupHelper {}
impl Validator for GroupHelper {}
impl Helper for GroupHelper {}

fn session(
    mut lines: impl Lines,
    store: &Store,
    out: &mut impl Write,
    style: &Style,
    group: Option<&str>,
    hint: bool,
) -> Result<(), String> {
    let io_err = |e: std::io::Error| format!("could not read or write: {e}");
    if hint {
        writeln!(out, "{}", style.hint(HINT)).map_err(io_err)?;
    }
    let prompt = style.bold(PROMPT);
    let mut added = 0usize;
    while let Some(line) = lines.read(&prompt, out)? {
        let text = line.trim();
        if text.is_empty() {
            break;
        }
        let (text, line_group) = match split_group(text) {
            Ok(split) => split,
            Err(message) => {
                writeln!(out, "{}", style.error(&message)).map_err(io_err)?;
                continue;
            }
        };
        let filed_in = line_group.as_deref().or(group);
        let task = store.add(text, filed_in)?;
        if let Some(path) = filed_in {
            lines.learn(path);
        }
        added += 1;
        writeln!(out, "added {}", style.id(&task.id.to_string())).map_err(io_err)?;
    }
    if added > 0 {
        let noun = if added == 1 { "task" } else { "tasks" };
        writeln!(out, "{}", style.ok(&format!("saved {added} {noun}"))).map_err(io_err)?;
    }
    Ok(())
}

/// Splits a leading `@path` off a line: `@work/projx buy milk` files "buy milk" in that group.
/// A line without one is returned whole, so it uses the session's group.
fn split_group(line: &str) -> Result<(&str, Option<String>), String> {
    let Some(rest) = line.strip_prefix('@') else {
        return Ok((line, None));
    };
    let (path, text) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("put the task after @{path}, on the same line"));
    }
    Ok((text, Some(normalize_group(path)?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::path::PathBuf;

    fn temp_store(name: &str) -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("coach-inter-{name}-{}", std::process::id())); // nosemgrep
        let _ = std::fs::remove_dir_all(&dir);
        (Store::open(&dir.join("coach.db")).unwrap(), dir)
    }

    fn session(store: &Store, input: &str, prompts: bool) -> (Result<(), String>, String) {
        let mut out = Vec::new();
        let result = run(
            store,
            &mut Cursor::new(input.to_string()),
            &mut out,
            &Style::PLAIN,
            prompts,
            None,
        );
        (result, String::from_utf8(out).unwrap())
    }

    fn texts(store: &Store) -> Vec<String> {
        store
            .list(None)
            .unwrap()
            .into_iter()
            .map(|t| t.text)
            .collect()
    }

    #[test]
    fn each_line_becomes_a_task_until_a_blank_line() {
        let (store, dir) = temp_store("blank");
        let (result, out) = session(&store, "buy milk\n  call mum \n\nnever added\n", false);
        result.unwrap();
        assert_eq!(texts(&store), ["buy milk", "call mum"]);
        assert_eq!(out, "added 1\nadded 2\nsaved 2 tasks\n");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn end_of_input_finishes_and_a_last_line_without_newline_counts() {
        let (store, dir) = temp_store("eof");
        let (result, out) = session(&store, "one\ntwo", false);
        result.unwrap();
        assert_eq!(texts(&store), ["one", "two"]);
        assert!(out.ends_with("saved 2 tasks\n"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_task_is_singular_and_nothing_typed_saves_nothing_quietly() {
        let (store, dir) = temp_store("count");
        assert_eq!(
            session(&store, "solo\n", false).1,
            "added 1\nsaved 1 task\n"
        );
        let (empty, dir2) = temp_store("none");
        assert_eq!(session(&empty, "\n", false).1, "");
        assert!(texts(&empty).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(dir2).unwrap();
    }

    fn names(found: Vec<Pair>) -> Vec<String> {
        found.into_iter().map(|p| p.replacement).collect()
    }

    fn known() -> Vec<String> {
        ["personal", "work", "work/projx", "work/projy"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn tab_after_an_at_offers_matching_groups_and_a_single_match_gets_a_space() {
        let groups = known();
        assert_eq!(names(complete_group(&groups, "@", 1)).len(), 4);
        assert_eq!(
            names(complete_group(&groups, "@work/", 6)),
            ["@work/projx", "@work/projy"]
        );
        assert_eq!(
            names(complete_group(&groups, "@WORK/projx", 11)),
            ["@work/projx "]
        );
        assert_eq!(names(complete_group(&groups, "@per", 4)), ["@personal "]);
    }

    #[test]
    fn tab_offers_nothing_outside_the_first_at_word() {
        let groups = known();
        assert!(complete_group(&groups, "buy @wo", 7).is_empty());
        assert!(complete_group(&groups, "@work buy", 9).is_empty());
        assert!(complete_group(&groups, "@zzz", 4).is_empty());
        assert!(complete_group(&groups, "", 0).is_empty());
    }

    #[test]
    fn a_group_used_in_the_session_is_offered_with_its_parents() {
        let mut helper = GroupHelper { groups: known() };
        helper.learn("home/garden");
        assert_eq!(
            names(complete_group(&helper.groups, "@ho", 3)),
            ["@home", "@home/garden"]
        );
    }

    #[test]
    fn prompts_appear_only_when_asked() {
        let (store, dir) = temp_store("prompt");
        let (_, shown) = session(&store, "a\n\n", true);
        assert!(shown.starts_with(HINT));
        assert_eq!(shown.matches(PROMPT).count(), 2);
        let (_, quiet) = session(&store, "b\n\n", false);
        assert!(!quiet.contains(PROMPT) && !quiet.contains(HINT));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
