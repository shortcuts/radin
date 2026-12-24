use std::io::{IsTerminal, Read, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdin: Option<String> = None;
    if reads_stdin(&args) && !std::io::stdin().is_terminal() && !stdin_is_socket() {
        let mut b = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut b);
        stdin = Some(String::from_utf8_lossy(&b).into_owned());
    }
    let (code, out, err) = radin::run_in(
        &args,
        &|k| std::env::var(k).ok(),
        std::io::stdout().is_terminal(),
        &std::env::current_dir().unwrap_or_default(),
        stdin.as_deref(),
    );
    // `print!` panics when the reader closes the pipe early, as `| head` does
    let _ = std::io::stdout().write_all(out.as_bytes());
    let _ = std::io::stderr().write_all(err.as_bytes());
    std::process::exit(code);
}

fn reads_stdin(args: &[String]) -> bool {
    let mut words = args
        .iter()
        .filter(|a| !a.starts_with('-') && !["claude", "agents"].contains(&a.as_str()));
    let wants = match words.next().map(String::as_str) {
        Some("scope" | "install" | "update" | "hook") => true,
        Some("state") => match words.next().map(String::as_str) {
            Some("steps-init" | "review-findings" | "task-status") => true,
            Some("base-failing") => args.iter().any(|a| a == "--set"),
            _ => false,
        },
        _ => false,
    };
    wants
        && !args
            .iter()
            .any(|a| ["--yes", "--update", "--list"].contains(&a.as_str()))
}

// An agent's shell passes an open socket on stdin that never reaches EOF.
fn stdin_is_socket() -> bool {
    use std::os::fd::AsFd;
    use std::os::unix::fs::FileTypeExt;
    std::io::stdin()
        .as_fd()
        .try_clone_to_owned()
        .map(std::fs::File::from)
        .and_then(|f| f.metadata())
        .is_ok_and(|m| m.file_type().is_socket())
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_stdin_only_for_verbs_that_take_it() {
        for (args, want) in [
            ("state steps-init", true),
            ("state review-findings", true),
            ("state task-status t", true),
            ("state base-failing t --set", true),
            ("state base-failing t", false),
            ("state task-report t", false),
            ("install --yes", false),
            ("backlog add fix t", false),
        ] {
            let v: Vec<String> = args.split(' ').map(String::from).collect();
            assert_eq!(super::reads_stdin(&v), want, "{args}");
        }
    }
}
