use crate::{jsonedit, prompt, Ctx, Out};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

const SUFFIX: &str = "/.radin/bin/radin hook comments";
const MAX_LINES: usize = 20;

pub fn run(c: &Ctx, args: &[String]) -> Out {
    match args.first().map(String::as_str) {
        Some("comments") => (0, comments(c).unwrap_or_default(), String::new()),
        _ => (1, String::new(), "usage: radin hook comments\n".into()),
    }
}

fn markers(path: &str) -> &'static [&'static str] {
    let p = Path::new(path);
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or(name);
    match ext {
        "Makefile" | "makefile" | "Dockerfile" | "sh" | "bash" | "zsh" | "fish" | "py" | "rb"
        | "pl" | "yaml" | "yml" | "toml" | "mk" | "tf" | "r" | "R" => &["#"],
        "sql" | "lua" | "hs" => &["--"],
        "rs" | "go" | "c" | "h" | "cc" | "cpp" | "hpp" | "java" | "kt" | "swift" | "js" | "jsx"
        | "mjs" | "cjs" | "ts" | "tsx" | "cs" | "scala" | "dart" | "php" | "proto" | "zig" => {
            &["//", "/*"]
        }
        _ => &[],
    }
}

fn is_directive(l: &str) -> bool {
    ["#!", "//go:", "//nolint"].iter().any(|d| l.starts_with(d))
}

fn edits(input: &Value) -> Option<Vec<(&str, &str)>> {
    fn s<'a>(v: &'a Value, k: &str) -> &'a str {
        v.get(k).and_then(Value::as_str).unwrap_or("")
    }
    let t = input.get("tool_input")?;
    match input.get("tool_name")?.as_str()? {
        "Edit" => Some(vec![(s(t, "old_string"), s(t, "new_string"))]),
        "Write" => Some(vec![("", s(t, "content"))]),
        "MultiEdit" => Some(
            t.get("edits")?
                .as_array()?
                .iter()
                .map(|e| (s(e, "old_string"), s(e, "new_string")))
                .collect(),
        ),
        _ => None,
    }
}

/// shortcut: a Write over an existing file reports its old comments too, since PostToolUse runs after the old text is gone.
fn added_comments(path: &str, pairs: &[(&str, &str)]) -> Vec<String> {
    let marks = markers(path);
    let mut found = Vec::new();
    for (old, new) in pairs {
        let before: HashSet<&str> = old.lines().map(str::trim).collect();
        for l in new.lines().map(str::trim) {
            let comment = marks.iter().any(|m| l.starts_with(m)) && !is_directive(l);
            if comment && !before.contains(l) {
                found.push(l.to_string());
            }
        }
    }
    found
}

fn comments(c: &Ctx) -> Option<String> {
    let input: Value = serde_json::from_str(&c.stdin).ok()?;
    let path = input.get("tool_input")?.get("file_path")?.as_str()?;
    let lines = added_comments(path, &edits(&input)?);
    if lines.is_empty() {
        return None;
    }
    let rule =
        prompt::fence(&fs::read_to_string(prompt::md_dir(c).join("radin-comment-rule.md")).ok()?);
    if rule.is_empty() {
        return None;
    }
    let mut shown = lines[..lines.len().min(MAX_LINES)].join("\n");
    if lines.len() > MAX_LINES {
        shown += &format!("\n({} more)", lines.len() - MAX_LINES);
    }
    let context = format!(
        "{rule}\n\nThis edit to {path} adds these comment lines:\n{shown}\n\nDelete or rewrite each line above that fails the comment rule."
    );
    let out = json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": context}});
    Some(format!("{out}\n"))
}

fn is_ours(entry: &Value) -> bool {
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|h| {
            h.get("command")
                .and_then(Value::as_str)
                .is_some_and(|s| s.ends_with(SUFFIX))
        })
}

/// Adds or removes radin's comment hook in the Claude `settings.json`; any home's copy counts as radin's.
pub fn wire(c: &Ctx, add: bool) -> Out {
    let settings = c.home.join(".claude/settings.json");
    let entry = json!({
        "matcher": "Edit|Write|MultiEdit",
        "hooks": [{"type": "command", "command": format!("{}{SUFFIX}", c.home.display())}],
    });
    jsonedit::edit_hook(
        &settings.to_string_lossy(),
        "PostToolUse",
        &entry,
        &is_ours,
        add,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Host;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    fn with_home<T>(stdin: &str, f: impl FnOnce(&Ctx, &Path) -> T) -> T {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().canonicalize().unwrap();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(home.join(".radin/lib")).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib/radin-comment-rule.md"),
            home.join(".radin/lib/radin-comment-rule.md"),
        )
        .unwrap();
        let env = |_: &str| None;
        let cli = |_: &Path, _: &[&str], _: &str| -> Out { panic!("nested call") };
        let c = Ctx {
            cwd: home.clone(),
            home: home.clone(),
            host: Host::Claude,
            stdin: stdin.to_string(),
            env: &env,
            cli: &cli,
        };
        f(&c, &home)
    }

    #[test]
    fn comments_reports_only_added_comment_lines_of_code_files() {
        let cases: &[(&str, &str, &[&str])] = &[
            (
                r##"{"tool_name":"Edit","tool_input":{"file_path":"/r/a.go","old_string":"x := 1","new_string":"// set x\nx := 1"}}"##,
                "Go // added",
                &["// set x"],
            ),
            (
                r##"{"tool_name":"Edit","tool_input":{"file_path":"/r/a.go","old_string":"// keep\nx := 1","new_string":"// keep\nx := 2"}}"##,
                "unchanged comment",
                &[],
            ),
            (
                r##"{"tool_name":"Write","tool_input":{"file_path":"/r/run.sh","content":"#!/bin/sh\n# loop forever\nwhile :; do :; done"}}"##,
                "shell # without the shebang",
                &["# loop forever"],
            ),
            (
                r##"{"tool_name":"MultiEdit","tool_input":{"file_path":"/r/a.rs","edits":[{"old_string":"a","new_string":"/* b */\na"},{"old_string":"c","new_string":"c // d"}]}}"##,
                "MultiEdit block comment",
                &["/* b */"],
            ),
            (
                r##"{"tool_name":"Write","tool_input":{"file_path":"/r/README.md","content":"# Title\n// not code"}}"##,
                "markdown skipped",
                &[],
            ),
            (
                r##"{"tool_name":"Edit","tool_input":{"file_path":"/r/a.go","old_string":"","new_string":"//go:build linux\nx := 1"}}"##,
                "no comments",
                &[],
            ),
            ("{bad", "bad JSON", &[]),
            (
                r##"{"tool_name":"Bash","tool_input":{"file_path":"/r/a.go","command":"// x"}}"##,
                "unknown tool",
                &[],
            ),
        ];
        for (stdin, name, want) in cases {
            with_home(stdin, |c, _| {
                let (code, out, err) = run(c, &["comments".into()]);
                assert_eq!((code, err.as_str()), (0, ""), "{name}");
                if want.is_empty() {
                    assert_eq!(out, "", "{name}");
                    return;
                }
                let v: Value = serde_json::from_str(&out).unwrap();
                let o = &v["hookSpecificOutput"];
                assert_eq!(o["hookEventName"], "PostToolUse", "{name}");
                let ctx = o["additionalContext"].as_str().unwrap();
                assert!(
                    ctx.starts_with("Write no code comment by default."),
                    "{name}: {ctx}"
                );
                let tail = ctx.split_once("comment lines:\n").unwrap().1;
                let got: Vec<&str> = tail.split("\n\n").next().unwrap().lines().collect();
                assert_eq!(got, *want, "{name}");
            });
        }
    }

    #[test]
    fn comments_stays_silent_without_the_rule_file() {
        let edit = r#"{"tool_name":"Edit","tool_input":{"file_path":"/r/a.go","old_string":"","new_string":"// x"}}"#;
        with_home(edit, |c, h| {
            fs::remove_file(h.join(".radin/lib/radin-comment-rule.md")).unwrap();
            assert_eq!(
                run(c, &["comments".into()]),
                (0, String::new(), String::new())
            );
        });
    }

    fn settings(h: &Path) -> PathBuf {
        h.join(".claude/settings.json")
    }

    #[test]
    fn wire_adds_one_entry_keeps_foreign_hooks_and_unwire_removes_only_it() {
        with_home("", |c, h| {
            let foreign =
                r#"{"matcher": "Bash", "hooks": [{"type": "command", "command": "rtk hook"}]}"#;
            let other_home = r#"{"matcher": "Edit|Write|MultiEdit", "hooks": [{"type": "command", "command": "/Users/other/.radin/bin/radin hook comments"}]}"#;
            fs::create_dir_all(h.join("real")).unwrap();
            fs::write(
                h.join("real/settings.json"),
                format!(r#"{{"env": {{"A": "1"}}, "hooks": {{"PreToolUse": [{foreign}], "PostToolUse": [{foreign}, {other_home}]}}, "model": "x"}}"#),
            )
            .unwrap();
            symlink(h.join("real/settings.json"), settings(h)).unwrap();
            for _ in 0..3 {
                assert_eq!(wire(c, true).0, 0);
            }
            assert!(settings(h).is_symlink());
            let t = fs::read_to_string(h.join("real/settings.json")).unwrap();
            let cmd = format!("\"{}/.radin/bin/radin hook comments\"", h.display());
            assert_eq!(t.matches(&cmd).count(), 1, "{t}");
            assert!(!t.contains("/Users/other"), "{t}");
            assert_eq!(t.matches("rtk hook").count(), 2, "{t}");
            let keys: Vec<usize> = ["\"env\"", "\"hooks\"", "\"model\""]
                .iter()
                .map(|k| t.find(k).unwrap())
                .collect();
            assert!(keys.windows(2).all(|w| w[0] < w[1]), "{t}");
            assert_eq!(wire(c, false).0, 0);
            let t = fs::read_to_string(h.join("real/settings.json")).unwrap();
            assert!(!t.contains("hook comments"), "{t}");
            assert_eq!(t.matches("rtk hook").count(), 2, "{t}");
        });
    }
}
