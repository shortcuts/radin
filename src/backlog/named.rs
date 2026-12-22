use super::index::{Entry, Index};
use super::plan::changes_of;
use super::{Ctx, Io, R};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn normalize(p: &str) -> String {
    let mut p = p;
    while let Some(r) = p.strip_prefix("./") {
        p = r;
    }
    p.trim_end_matches('/').to_string()
}

fn safe(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && p != ".radin"
        && !p.starts_with(".radin/")
        && !p.starts_with(".git/")
        && !p.split('/').any(|c| c == "..")
}

fn strip_line(loc: &str) -> &str {
    match loc.rsplit_once(':') {
        Some((p, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => p,
        _ => loc,
    }
}

fn cited(text: &str, exists: impl Fn(&str) -> bool) -> Vec<String> {
    let set: BTreeSet<String> = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || "_./-".contains(c)))
        .map(|t| normalize(t).trim_end_matches('.').to_string())
        .filter(|t| safe(t) && exists(t))
        .collect();
    set.into_iter().collect()
}

/// Files a task's location, plan `## Changes` and body name; a directory is not a file.
fn named(root: &Path, idx: &Index, e: &Entry, io: &mut Io) -> BTreeSet<String> {
    let mut raw: Vec<String> = Vec::new();
    raw.extend(e.opt("location").map(|l| strip_line(&l).to_string()));
    for pf in e.arr("plan") {
        match fs::read_to_string(root.join(&pf)) {
            Ok(t) => raw.extend(changes_of(&t)),
            Err(_) => io
                .err
                .push_str(&format!("radin-backlog: plan file not found: {pf}\n")),
        }
    }
    let mut out: BTreeSet<String> = raw
        .iter()
        .filter(|p| !p.ends_with('/'))
        .map(|p| normalize(p))
        .filter(|p| safe(p) && !root.join(p).is_dir())
        .collect();
    let body = fs::read_to_string(idx.entry_path(e)).unwrap_or_default();
    out.extend(cited(&body, |t| root.join(t).is_file()));
    out
}

pub fn named_files(cx: &Ctx, io: &mut Io) -> R {
    let idx = Index::load(cx.ns.backlog_index.clone())?;
    for e in &idx.entries {
        for f in named(&cx.ns.repo_root, &idx, e, io) {
            io.out.push_str(&format!("{}\t{f}\n", e.id()));
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cited_keeps_existing_files_and_drops_line_suffixes_dots_and_state_paths() {
        let exists = |t: &str| t == "src/a.rs" || t == "x/y.md";
        let text =
            "see src/a.rs:12, ./src/a.rs. also ../src/a.rs /src/a.rs .radin/x.md docs x/y.md";
        assert_eq!(cited(text, exists), vec!["src/a.rs", "x/y.md"]);
    }

    #[test]
    fn normalize_strips_dot_slash_and_trailing_slash() {
        assert_eq!(normalize("./././src/"), "src");
        assert_eq!(normalize("a/b.rs"), "a/b.rs");
    }

    #[test]
    fn strip_line_removes_only_a_numeric_suffix() {
        assert_eq!(strip_line("src/a.rs:12"), "src/a.rs");
        assert_eq!(strip_line("src/a.rs:x"), "src/a.rs:x");
        assert_eq!(strip_line("src/a.rs"), "src/a.rs");
    }
}
