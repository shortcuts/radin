//! The raw signals `/radin-learn` turns into rules: user turns that redirect an agent, and the failure notes radin journals.
use super::repos::repo_dirs;
use super::transcripts::jsonl_files;
use super::{row, Rows};
use crate::Ctx;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Words that open or carry a redirect; matched as whole words in the first 200 characters.
const REDIRECT: &[&str] = &[
    "no", "not", "don't", "dont", "never", "stop", "wrong", "instead", "why", "should", "again",
    "still", "revert", "undo", "none", "didn't", "isn't", "doesn't", "forgot", "missed",
];

/// True when a typed user turn reads as a correction of the agent's last move.
pub(super) fn redirects(text: &str) -> bool {
    let head: String = text.chars().take(200).collect::<String>().to_lowercase();
    head.split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .any(|w| REDIRECT.contains(&w))
}

fn repo_of(cwd: &str) -> String {
    Path::new(cwd)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The newest `per_repo` user turns per repo that redirect the agent, skipping each session's opening turn.
pub(super) fn corrections(root: &Path, since: &str, per_repo: usize) -> Rows {
    let mut files = Vec::new();
    jsonl_files(root, &mut files);
    let mut by: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for f in files.iter().filter(|f| !f.iter().any(|p| p == "subagents")) {
        let Ok(text) = fs::read_to_string(f) else {
            continue;
        };
        let mut opened = false;
        for l in text.lines().filter(|l| l.contains("\"type\":\"user\"")) {
            let Ok(j) = serde_json::from_str::<Value>(l) else {
                continue;
            };
            let Some(msg) = j["message"]["content"].as_str() else {
                continue;
            };
            if j["isMeta"].as_bool() == Some(true)
                || j["isSidechain"].as_bool() == Some(true)
                || msg.trim_start().starts_with('<')
                || msg.contains("<teammate-message")
                || msg.contains("<cross-session-message")
            {
                continue;
            }
            let ts = j["timestamp"].as_str().unwrap_or("");
            let day = ts.get(..10).unwrap_or("").to_string();
            if !std::mem::replace(&mut opened, true) || (!since.is_empty() && day.as_str() < since)
            {
                continue;
            }
            if redirects(msg) {
                let one: String = msg.split_whitespace().collect::<Vec<_>>().join(" ");
                let cut: String = one.chars().take(240).collect();
                by.entry(repo_of(j["cwd"].as_str().unwrap_or("")))
                    .or_default()
                    .push((ts.to_string(), cut));
            }
        }
    }
    let mut rows = vec![row(["repo", "day", "turn"])];
    for (repo, mut v) in by {
        v.sort_by(|a, b| b.0.cmp(&a.0));
        for (ts, t) in v.into_iter().take(per_repo) {
            rows.push(vec![repo.clone(), ts.get(..10).unwrap_or("").into(), t]);
        }
    }
    rows
}

const FAILURE_EVENTS: &[&str] = &[
    "failed",
    "blocked",
    "gate-red",
    "debug",
    "weakened",
    "verify-edit",
];

/// The newest `per_kind` journal details per repo and failure event.
pub(super) fn failures(c: &Ctx, root: &Path, since: &str, per_kind: usize) -> Rows {
    let mut rows = vec![row(["repo", "event", "day", "task", "detail"])];
    for (name, dir) in repo_dirs(root) {
        let j = c.nested(&dir, &["state", "journal-tail", "1000000"]);
        if j.0 != 0 {
            continue;
        }
        let mut kept: BTreeMap<&str, Vec<Vec<String>>> = BTreeMap::new();
        for l in j.1.lines().rev() {
            let Ok(v) = serde_json::from_str::<Value>(l) else {
                continue;
            };
            let ev = v["event"].as_str().unwrap_or("");
            let Some(ev) = FAILURE_EVENTS.iter().find(|e| **e == ev) else {
                continue;
            };
            let day = v["ts"]
                .as_str()
                .unwrap_or("")
                .get(..10)
                .unwrap_or("")
                .to_string();
            if !since.is_empty() && day.as_str() < since {
                continue;
            }
            let k = kept.entry(ev).or_default();
            if k.len() < per_kind {
                let detail: String = v["detail"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(240)
                    .collect();
                k.push(vec![
                    name.clone(),
                    ev.to_string(),
                    day,
                    v["id"].as_str().unwrap_or("").into(),
                    detail,
                ]);
            }
        }
        rows.extend(kept.into_values().flatten());
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrections_skip_the_opening_turn_meta_sidechain_commands_and_old_days() {
        let d = tempfile::tempdir().unwrap();
        let turn = |text: &str, ts: &str, extra: &str| {
            format!(
                r#"{{"type":"user","cwd":"/x/repo-a","timestamp":"{ts}",{extra}"message":{{"content":"{text}"}}}}"#
            )
        };
        let lines = [
            turn("no, open with this", "2026-12-01T00:00:00Z", ""),
            turn("no meta", "2026-12-02T00:00:00Z", r#""isMeta":true,"#),
            turn("no side", "2026-12-02T00:00:00Z", r#""isSidechain":true,"#),
            turn(
                "<command-name>/no</command-name>",
                "2026-12-02T00:00:00Z",
                "",
            ),
            turn(
                "Another Claude session sent a message: <teammate-message>no, stop</teammate-message>",
                "2026-12-02T00:00:00Z",
                "",
            ),
            turn("why did you skip it", "2026-11-01T00:00:00Z", ""),
            turn("do the next one", "2026-12-03T00:00:00Z", ""),
            turn("don't   commit that", "2026-12-04T00:00:00Z", ""),
        ];
        fs::create_dir_all(d.path().join("p/s/subagents")).unwrap();
        fs::write(d.path().join("p/s.jsonl"), lines.join("\n")).unwrap();
        fs::write(
            d.path().join("p/s/subagents/agent-a.jsonl"),
            turn("no", "2026-12-05T00:00:00Z", ""),
        )
        .unwrap();
        assert_eq!(
            corrections(d.path(), "2026-11-15", 40),
            vec![
                row(["repo", "day", "turn"]),
                row(["repo-a", "2026-12-04", "don't commit that"]),
            ]
        );
    }

    #[test]
    fn a_redirect_word_marks_a_correction_and_plain_requests_pass() {
        for t in [
            "seems like none of those things are worth borrowing",
            "No, use the existing helper",
            "why did you skip the test?",
            "don't commit that",
        ] {
            assert!(redirects(t), "{t}");
        }
        for t in [
            "implement 1 and 3 directly on main",
            "nothing to add",
            "knot theory",
        ] {
            assert!(!redirects(t), "{t}");
        }
    }
}
