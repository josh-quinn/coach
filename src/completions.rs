//! `coach completions <bash|zsh|fish>`: a shell script that completes commands and, after
//! `--group`, `-g` or `coach move <id>`, the group names you have used.
use crate::help::COMMANDS;

pub const SHELLS: [&str; 3] = ["bash", "zsh", "fish"];

/// Returns the script for `shell`, or `None` for a shell coach does not know.
pub fn script(shell: &str) -> Option<String> {
    let mut names: Vec<&str> = COMMANDS.iter().map(|d| d.name).collect();
    names.extend(COMMANDS.iter().filter_map(|d| d.alias));
    let names = names.join(" ");
    let groups = "coach groups --names 2>/dev/null";
    match shell {
        "bash" => Some(format!(
            r#"_coach() {{
    local cur prev
    cur=${{COMP_WORDS[COMP_CWORD]}}
    prev=${{COMP_WORDS[COMP_CWORD-1]}}
    if [ "$COMP_CWORD" -eq 1 ]; then
        COMPREPLY=($(compgen -W "{names}" -- "$cur"))
    elif [ "$prev" = --group ] || [ "$prev" = -g ] || {{ [ "${{COMP_WORDS[1]}}" = move ] && [ "$COMP_CWORD" -eq 3 ]; }}; then
        COMPREPLY=($(compgen -W "none $({groups})" -- "$cur"))
    else
        COMPREPLY=($(compgen -W "--group" -- "$cur"))
    fi
}}
complete -F _coach coach
"#
        )),
        "zsh" => Some(format!(
            r#"#compdef coach
_coach() {{
    local -a groups
    if (( CURRENT == 2 )); then
        compadd -- {names}
    elif [[ $words[CURRENT-1] == (--group|-g) ]] || [[ $words[2] == move && CURRENT == 4 ]]; then
        groups=(${{(f)"$({groups})"}})
        compadd -- none $groups
    else
        compadd -- --group
    fi
}}
compdef _coach coach
"#
        )),
        "fish" => Some(format!(
            r#"complete -c coach -f
complete -c coach -n __fish_use_subcommand -a "{names}"
complete -c coach -s g -l group -x -a "({groups})"
complete -c coach -n "__fish_seen_subcommand_from move" -a "none ({groups})"
"#
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shell_script_names_every_command_and_asks_coach_for_groups() {
        for shell in SHELLS {
            let text = script(shell).unwrap();
            for doc in &COMMANDS {
                assert!(text.contains(doc.name), "{shell} lacks {}", doc.name);
            }
            assert!(text.contains("coach groups --names"), "{shell}");
        }
    }

    #[test]
    fn an_unknown_shell_has_no_script() {
        assert_eq!(script("tcsh"), None);
    }
}
