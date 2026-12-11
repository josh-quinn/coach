use std::process::ExitCode;

const USAGE: &str = "usage: coach [--version | --help]";

/// Turns the command-line arguments (without the program name) into the text to print.
fn run(args: &[String]) -> Result<String, String> {
    match args {
        [] => Ok(USAGE.to_string()),
        [a] if a == "--version" || a == "-V" => Ok(format!("coach {}", env!("CARGO_PKG_VERSION"))),
        [a] if a == "--help" || a == "-h" => Ok(USAGE.to_string()),
        _ => Err(format!("unknown arguments: {}\n{USAGE}", args.join(" "))),
    }
}

fn main() -> ExitCode {
    // Opengrep's rust.lang.security.args warns that argv[0] can't be trusted; it is skipped
    // here and no argument is used for a security decision.
    let args: Vec<String> = std::env::args().skip(1).collect(); // nosemgrep
    match run(&args) {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn version_prints_crate_version() {
        let want = format!("coach {}", env!("CARGO_PKG_VERSION"));
        assert_eq!(run(&args(&["--version"])), Ok(want.clone()));
        assert_eq!(run(&args(&["-V"])), Ok(want));
    }

    #[test]
    fn no_args_and_help_print_usage() {
        assert_eq!(run(&[]), Ok(USAGE.to_string()));
        assert_eq!(run(&args(&["--help"])), Ok(USAGE.to_string()));
    }

    #[test]
    fn unknown_arguments_are_an_error() {
        let err = run(&args(&["--bogus"])).unwrap_err();
        assert!(err.starts_with("unknown arguments: --bogus"));
    }
}
