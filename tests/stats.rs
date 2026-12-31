#[path = "common/cli.rs"]
mod cli;
mod common;

use radin::{Ctx, Host, Out};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct W {
    _t: tempfile::TempDir,
    home: PathBuf,
}

fn w() -> W {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().canonicalize().unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    W { _t: t, home }
}

fn line(ts: &str, body: &str) -> String {
    format!("{{\"timestamp\":\"{ts}T10:00:00Z\",{body}}}\n")
}

fn transcripts(w: &W) -> PathBuf {
    let root = w.home.join(".claude/projects");
    let p = root.join("p1");
    fs::create_dir_all(p.join("s2/subagents")).unwrap();
    let skill = |id: &str| {
        format!("\"message\":{{\"content\":[{{\"id\":\"{id}\",\"name\":\"Skill\",\"input\":{{\"skill\":\"caveman:caveman\"}}}}]}}")
    };
    let agent = |id: &str, extra: &str| {
        format!("\"message\":{{\"content\":[{{\"id\":\"{id}\",\"name\":\"Agent\",\"input\":{{{extra}}}}}]}}")
    };
    let note = |tid: &str, tu: &str, st: &str, tk: u32| {
        format!("\"content\":\"<task-notification><task-id>{tid}</task-id><tool-use-id>{tu}</tool-use-id><status>{st}</status><subagent_tokens>{tk}</subagent_tokens><tool_uses>5</tool_uses><duration_ms>20000</duration_ms></task-notification>\"")
    };
    let mut s1 = String::new();
    s1 += &line("2025-01-02", &skill("toolu_S1"));
    s1 += &line("2025-01-02", &skill("toolu_S1"));
    s1 += &line(
        "2025-01-02",
        "\"message\":{\"content\":\"<command-name>/radin-batch</command-name>\"}",
    );
    s1 += &line(
        "2025-01-02",
        "\"message\":{\"content\":\"<command-name>/radin-batch</command-name>\"}",
    );
    s1 += &line("2025-01-02", &agent("toolu_A1", "\"subagent_type\":\"general-purpose\",\"model\":\"sonnet\",\"name\":\"radin-execution-my-task\""));
    s1 += &line(
        "2025-01-02",
        &agent("toolu_A2", "\"subagent_type\":\"caveman:cavecrew-builder\""),
    );
    // An agent-team teammate reports no task-notification: its own transcript is the usage.
    s1 += &line(
        "2025-01-02",
        &agent(
            "toolu_A3",
            "\"model\":\"sonnet\",\"name\":\"radin-planning-team-task\"",
        ),
    );
    s1 += &line("2025-01-02", "\"message\":{\"content\":[{\"tool_use_id\":\"toolu_A3\",\"type\":\"tool_result\"}]},\"toolUseResult\":{\"status\":\"teammate_spawned\",\"agentId\":\"aradin-planning-team-task-ab12\"}");
    fs::create_dir_all(p.join("s1/subagents")).unwrap();
    let turn = |time: &str, block: &str, stop: &str, n: u32| {
        format!("{{\"timestamp\":\"2025-01-02T{time}Z\",\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"{block}\"}}],\"stop_reason\":\"{stop}\",\"usage\":{{\"input_tokens\":{n},\"cache_creation_input_tokens\":{n},\"cache_read_input_tokens\":{n},\"output_tokens\":{n}}}}}}}\n")
    };
    fs::write(
        p.join("s1/subagents/agent-aradin-planning-team-task-ab12.jsonl"),
        turn(
            "10:00:00.500",
            "tool_use\",\"id\":\"toolu_T1",
            "tool_use",
            1,
        ) + &turn(
            "10:00:40.000",
            "tool_use\",\"id\":\"toolu_T2",
            "tool_use",
            2,
        ) + &turn("10:01:30.900", "text", "end_turn", 175),
    )
    .unwrap();
    s1 += &line("2025-01-02", &note("tk1", "toolu_A1", "completed", 1000));
    s1 += &line("2025-01-02", &note("tk1", "toolu_A1", "completed", 3000));
    s1 += &line("2025-01-02", &note("tk2", "toolu_A2", "failed", 500));
    s1 += &line("2025-01-02", "\"attachment\":{\"type\":\"hook_success\",\"hookName\":\"SubagentStart:x\",\"toolUseID\":\"toolu_h1\",\"content\":\"hello there\"}");
    s1 += &line("2025-01-02", "\"attachment\":{\"type\":\"hook_success\",\"hookName\":\"SubagentStart:x\",\"toolUseID\":\"toolu_h1\",\"content\":\"hello there\"}");
    s1 += &line("2025-01-02", "\"attachment\":{\"type\":\"skill_listing\",\"content\":\"<command-name>/skipped</command-name>\"}");
    s1 += &line(
        "2025-01-02",
        "\"message\":{\"content\":\"plain text, no match\"}",
    );
    fs::write(p.join("s1.jsonl"), s1).unwrap();
    fs::write(
        p.join("s2/subagents/agent-1.jsonl"),
        line(
            "2024-12-01",
            "\"message\":{\"content\":\"<command-name>/old-skill</command-name>\"}",
        ),
    )
    .unwrap();
    root
}

fn no_cli(_: &Path, _: &[&str], _: &str) -> Out {
    (1, String::new(), String::new())
}

fn go(w: &W, args: &[&str], cli: &dyn Fn(&Path, &[&str], &str) -> Out) -> Out {
    go_on(Host::Claude, w, args, cli)
}

fn go_on(host: Host, w: &W, args: &[&str], cli: &dyn Fn(&Path, &[&str], &str) -> Out) -> Out {
    let h = w.home.to_string_lossy().into_owned();
    let bin = w.home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let real =
        String::from_utf8(Command::new("which").arg("git").output().unwrap().stdout).unwrap();
    let _ = std::os::unix::fs::symlink(real.trim(), bin.join("git"));
    let path = bin.to_string_lossy().into_owned();
    let env = move |k: &str| match k {
        "HOME" => Some(h.clone()),
        "PATH" => Some(path.clone()),
        _ => None,
    };
    let c = Ctx {
        cwd: w.home.clone(),
        home: w.home.clone(),
        host,
        stdin: String::new(),
        env: &env,
        cli,
    };
    let a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    radin::stats::run(&c, &a)
}

#[test]
fn the_routing_table_joins_each_landed_task_with_its_model_cost_and_later_fix() {
    let w = w();
    transcripts(&w);
    let root = w.home.join("Documents");
    let r = root.join("r1");
    fs::create_dir_all(r.join(".radin")).unwrap();
    cli::git(&r, &["init", "-q"]);
    at(&r, "feat: my task", "a.rs", 1_700_000_000);
    at(&r, "feat: flagged", "b.rs", 1_700_000_100);
    at(&r, "fix: oops", "a.rs", 1_700_000_200);
    let hash = |rev: &str| cli::git(&r, &["rev-parse", rev]).trim().to_string();
    let done = |id: &str, rev: &str, ts: &str, rest: &str| {
        format!(
            "{{\"id\":\"{id}\",\"commit\":\"{}\",\"ts\":\"{ts}T10:00:00Z\",\"plan\":\"\",{rest}}}\n",
            hash(rev)
        )
    };
    // my-task has a transcript. The one of `flagged` is pruned, so only its journal is left.
    let json = done(
        "my-task",
        "HEAD~2",
        "2025-01-02",
        "\"attempts\":2,\"debugged\":1,\"complexity\":\"medium\",\"planning\":\"\"",
    ) + &done(
        "flagged",
        "HEAD~1",
        "2025-01-02",
        "\"attempts\":1,\"debugged\":0,\"complexity\":\"\",\"planning\":\"needed\"",
    ) + &done(
        "legacy",
        "HEAD~1",
        "2025-01-02",
        "\"attempts\":1,\"debugged\":0,\"complexity\":\"\"",
    ) + &done(
        "too-old",
        "HEAD~1",
        "2020-01-02",
        "\"attempts\":1,\"debugged\":0,\"complexity\":\"low\"",
    );
    let ids: String = json
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('"').collect();
            format!("{}\t{}\n", f[3], f[7])
        })
        .collect();
    let journal = [
        r#"{"ts":"2025-01-02T10:00:00Z","event":"dispatch","id":"flagged","detail":"opus"}"#,
        r#"{"ts":"2025-01-02T10:00:00Z","event":"usage","id":"flagged","detail":"execution 9000 4 120000"}"#,
    ]
    .join("\n");
    let stub = move |_: &Path, a: &[&str], _: &str| -> Out {
        match (a[2], a[3], a.get(4)) {
            ("state", "completed-list", Some(&"--json")) => (0, json.clone(), String::new()),
            ("state", "completed-list", _) => (0, ids.clone(), String::new()),
            ("state", "journal-tail", _) => (0, journal.clone(), String::new()),
            _ => (1, String::new(), String::new()),
        }
    };
    let rs = root.to_string_lossy().into_owned();
    let since = [
        "--no-companions",
        "--repos-root",
        &rs,
        "--since",
        "2024-01-01",
    ];
    assert_eq!(
        table(&go(&w, &since, &stub).1, "radin routing"),
        vec![
            row(&[
                "route",
                "tasks",
                "share%",
                "models",
                "retried%",
                "debug%",
                "refixed%",
                "median-files",
                "1-2-files%",
                "tokens/task",
                "min/task"
            ]),
            row(&["flagged", "1", "33", "opus=1", "0", "0", "0", "1", "100", "9000", "2.0"]),
            row(&["medium", "1", "33", "sonnet=1", "100", "100", "100", "1", "100", "3000", "0.3"]),
            row(&[
                "unrecorded",
                "1",
                "33",
                "-",
                "0",
                "0",
                "0",
                "1",
                "100",
                "-",
                "-"
            ]),
        ]
    );
}

/// Rows of the table after `== title`, each as its cells; padding widths are not an oracle.
fn table(out: &str, title: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut on = false;
    for l in out.lines() {
        if let Some(t) = l.strip_prefix("== ") {
            on = t.starts_with(title);
        } else if on && !l.is_empty() {
            rows.push(
                l.split("  ")
                    .filter(|c| !c.is_empty())
                    .map(|c| c.trim().to_string())
                    .collect(),
            );
        }
    }
    rows
}

fn row(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|s| s.to_string()).collect()
}

const NO_REPOS: &[&str] = &["--no-repos", "--no-companions"];

fn args<'a>(extra: &[&'a str]) -> Vec<&'a str> {
    let mut v: Vec<&str> = NO_REPOS.to_vec();
    v.extend_from_slice(extra);
    v
}

#[test]
fn the_transcript_tables_count_skills_agents_roles_and_hooks() {
    let w = w();
    let root = transcripts(&w);
    let o = go(&w, &args(&[]), &no_cli);
    assert_eq!(o.0, 0, "{}", o.2);
    assert!(
        o.1.starts_with(&format!(
        "Transcripts: {}, 2024-12-01 to 2025-01-02 (older sessions are pruned by Claude Code)\n",
        root.display()
    )),
        "{}",
        o.1
    );
    assert_eq!(
        table(&o.1, "Skills"),
        vec![
            row(&[
                "vendor",
                "skill",
                "tool-calls",
                "typed",
                "sessions",
                "projects",
                "last"
            ]),
            row(&[
                "caveman",
                "caveman:caveman",
                "1",
                "0",
                "1",
                "1",
                "2025-01-02"
            ]),
            row(&["other", "old-skill", "0", "1", "1", "1", "2024-12-01"]),
            row(&["radin", "radin-batch", "0", "2", "1", "1", "2025-01-02"]),
        ]
    );
    assert_eq!(
        table(&o.1, "Stack by vendor"),
        vec![
            row(&["vendor", "uses (skills + sub-agents)"]),
            row(&["built-in", "2"]),
            row(&["caveman", "2"]),
            row(&["radin", "2"]),
            row(&["other", "1"]),
        ]
    );
    assert_eq!(
        table(&o.1, "Sub-agents"),
        vec![
            row(&[
                "vendor",
                "sub-agent",
                "calls",
                "finished",
                "completed",
                "failed",
                "other",
                "avg-tokens",
                "avg-tools",
                "avg-sec",
                "models"
            ]),
            row(&[
                "built-in",
                "general-purpose",
                "2",
                "2",
                "2",
                "0",
                "0",
                "1850",
                "3.5",
                "55",
                "sonnet=2"
            ]),
            row(&[
                "caveman",
                "caveman:cavecrew-builder",
                "1",
                "1",
                "0",
                "1",
                "0",
                "500",
                "5.0",
                "20",
                "inherit=1"
            ]),
        ]
    );
    assert_eq!(
        table(&o.1, "radin roles"),
        vec![
            row(&[
                "role",
                "finished",
                "tokens",
                "avg-tokens",
                "avg-tools",
                "avg-sec",
                "tools",
                "tasks"
            ]),
            row(&["execution", "1", "3000", "3000", "5.0", "20", "5", "1"]),
            row(&["planning", "1", "700", "700", "2.0", "90", "2", "1"]),
        ]
    );
    assert_eq!(
        table(&o.1, "radin tasks"),
        vec![
            row(&["task", "tokens"]),
            row(&["my-task", "3000"]),
            row(&["team-task", "700"]),
        ]
    );
    assert_eq!(
        table(&o.1, "Hooks"),
        vec![
            row(&[
                "event",
                "hook",
                "ran",
                "cancelled",
                "errors",
                "sessions",
                "last"
            ]),
            row(&[
                "SubagentStart",
                "hello there",
                "1",
                "0",
                "0",
                "1",
                "2025-01-02"
            ]),
        ]
    );
}

#[test]
fn since_drops_older_lines_and_narrows_the_span() {
    let w = w();
    transcripts(&w);
    let o = go(&w, &args(&["--since", "2025-01-01"]), &no_cli);
    assert!(o.1.contains(", 2025-01-02 to 2025-01-02 (older sessions are pruned by Claude Code) (since 2025-01-01)\n"));
    assert!(!o.1.contains("old-skill"));
}

#[test]
fn a_missing_transcript_directory_reports_on_stderr_and_stdout() {
    let w = w();
    let o = go(&w, &args(&[]), &no_cli);
    assert_eq!(o.0, 0);
    assert_eq!(o.1, "No transcript data found.\n");
    assert_eq!(
        o.2,
        format!(
            "radin stats: no transcripts at {}/.claude/projects\n",
            w.home.display()
        )
    );
}

#[test]
fn no_transcripts_skips_the_scan() {
    let w = w();
    transcripts(&w);
    let o = go(&w, &args(&["--no-transcripts"]), &no_cli);
    assert_eq!(o, (0, String::new(), String::new()));
}

#[test]
fn bad_flags_exit_1_with_usage() {
    let w = w();
    let o = go(&w, &["--bogus"], &no_cli);
    assert_eq!(o.0, 1);
    assert!(o.2.starts_with("usage: radin stats [--since YYYY-MM-DD]"));
    let o = go(&w, &["--since"], &no_cli);
    assert_eq!(
        (o.0, o.2.as_str()),
        (1, "radin stats: --since needs a date\n")
    );
    let o = go(&w, &["--repos-root"], &no_cli);
    assert_eq!(
        (o.0, o.2.as_str()),
        (1, "radin stats: --repos-root needs a dir\n")
    );
}

fn at(dir: &Path, msg: &str, file: &str, ts: i64) {
    fs::write(dir.join(file), format!("{msg}\n{ts}\n")).unwrap();
    cli::git(dir, &["add", file]);
    let d = format!("{ts} +0000");
    let o = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "-m",
            msg,
        ])
        .env("GIT_AUTHOR_DATE", &d)
        .env("GIT_COMMITTER_DATE", &d)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(o.status.success());
}

#[test]
fn repo_tables_count_journal_events_and_refixed_tasks() {
    let w = w();
    transcripts(&w);
    let root = w.home.join("Documents");
    let r = root.join("r1");
    fs::create_dir_all(r.join(".radin")).unwrap();
    fs::create_dir_all(root.join("plain")).unwrap();
    cli::git(&r, &["init", "-q"]);
    at(&r, "feat: task", "a.rs", 1_700_000_000);
    at(&r, "docs: note", "n.md", 1_700_000_100);
    at(&r, "fix: oops", "a.rs", 1_700_000_200);
    let task = cli::git(&r, &["rev-parse", "HEAD~2"]).trim().to_string();
    let journal = [
        r#"{"ts":"2025-01-02T10:00:00Z","event":"in_progress","id":"t1"}"#,
        r#"{"ts":"2025-01-02T10:00:00Z","event":"done","id":"t1"}"#,
        r#"{"ts":"2025-01-02T10:00:00Z","event":"usage","id":"t1","detail":"execution 1000 4 120000"}"#,
        r#"{"ts":"2025-01-02T10:00:00Z","event":"gate-red","detail":"ea fix-1"}"#,
        r#"{"ts":"2025-01-02T10:00:00Z","event":"weakened","id":"t1","detail":"a.rs (skip added)"}"#,
        r#"{"ts":"2025-01-02T10:00:00Z","event":"unstamped","id":"t1","detail":"abc"}"#,
        r#"{"ts":"2025-01-02T10:00:00Z","event":"unstamped","id":"t2","detail":"def"}"#,
        r#"{"ts":"2020-01-02T10:00:00Z","event":"failed","id":"t0"}"#,
        "not json",
    ]
    .join("\n");
    let stub = move |dir: &Path, a: &[&str], _: &str| -> Out {
        assert!(dir.ends_with("r1"));
        match (a[2], a[3]) {
            ("state", "completed-list") => (0, format!("t1\t{task}\n"), String::new()),
            ("state", "journal-tail") => (0, journal.clone() + "\n", String::new()),
            ("backlog", "count") => (0, "3\n".into(), String::new()),
            _ => (1, String::new(), String::new()),
        }
    };
    let rs = root.to_string_lossy().into_owned();
    let o = go(
        &w,
        &[
            "--no-companions",
            "--repos-root",
            &rs,
            "--since",
            "2024-01-01",
        ],
        &stub,
    );
    assert_eq!(o.0, 0, "{}", o.2);
    assert_eq!(
        table(&o.1, "radin repos under"),
        vec![
            row(&[
                "repo",
                "open",
                "started",
                "done",
                "failed",
                "blocked",
                "debug",
                "gate-red",
                "verify-edit",
                "weakened",
                "unstamped",
                "sub-agent-tokens",
                "sub-agent-tools",
                "sub-agent-min"
            ]),
            row(&["r1", "3", "1", "1", "0", "0", "0", "1", "0", "1", "2", "1000", "4", "2.0"]),
        ]
    );
    assert_eq!(
        table(&o.1, "Task outcomes"),
        vec![
            row(&["repo", "tasks", "missing", "refixed", "reverted", "clean%"]),
            row(&["r1", "1", "0", "1", "0", "0"]),
        ]
    );
    assert_eq!(
        table(&o.1, "Cost vs quality"),
        vec![
            row(&[
                "kind",
                "tokens/task",
                "tokens/tool",
                "failed%",
                "debug%",
                "clean%"
            ]),
            row(&["execution", "3000", "600", "-", "-", "-"]),
            row(&["planning", "700", "350", "-", "-", "-"]),
            row(&["all", "1850", "529", "0", "0", "0"]),
        ]
    );
    let sig = go(
        &w,
        &["--signals", "--repos-root", &rs, "--since", "2024-01-01"],
        &stub,
    );
    assert_eq!(
        table(&sig.1, "Failure notes under"),
        vec![
            row(&["repo", "event", "day", "task", "detail"]),
            row(&["r1", "gate-red", "2025-01-02", "ea fix-1"]),
            row(&["r1", "weakened", "2025-01-02", "t1", "a.rs (skip added)"]),
        ]
    );
    assert!(!sig.1.contains("radin repos under"), "{}", sig.1);
}

#[test]
fn companions_report_their_absence_and_no_companions_skips_them() {
    let w = w();
    let o = go(&w, &["--no-transcripts", "--no-repos"], &no_cli);
    assert_eq!(
        o.1,
        "\n== rtk gain\nradin stats: rtk gain failed\n\n== caveman-stats --all (counts only sessions that ran /caveman-stats)\nradin stats: caveman-stats.js not found under ~/.claude/plugins/cache/caveman\n"
    );
}

#[test]
fn the_repo_scan_reads_dot_radin_for_every_host() {
    let w = w();
    let root = w.home.join("repos");
    fs::create_dir_all(root.join("a/.radin")).unwrap();
    fs::create_dir_all(root.join("b/.claude")).unwrap();
    let rs = root.to_string_lossy().into_owned();
    let o = go_on(
        Host::Agents,
        &w,
        &["--no-transcripts", "--no-companions", "--repos-root", &rs],
        &no_cli,
    );
    let names: Vec<String> = table(&o.1, "radin repos under")
        .iter()
        .skip(1)
        .map(|r| r[0].clone())
        .collect();
    assert_eq!(names, ["a"]);
}

#[test]
fn context_load_bills_a_request_s_growth_to_the_radin_results_by_size() {
    let w = w();
    let p = w.home.join(".claude/projects/p1");
    fs::create_dir_all(&p).unwrap();
    let req = |id: &str, total: u32, out: u32, uses: &str| {
        line(
            "2026-02-01",
            &format!("\"type\":\"assistant\",\"requestId\":\"{id}\",\"message\":{{\"usage\":{{\"input_tokens\":100,\"cache_creation_input_tokens\":0,\"cache_read_input_tokens\":{},\"output_tokens\":{out}}},\"content\":[{uses}]}}", total - 100),
        )
    };
    let result = |id: &str| {
        format!(
            "{{\"type\":\"tool_result\",\"tool_use_id\":\"{id}\",\"content\":\"{}\"}}",
            "x".repeat(400)
        )
    };
    let skill = "{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"Skill\",\"input\":{\"skill\":\"radin-plan\"}}";
    let bash = "{\"type\":\"tool_use\",\"id\":\"toolu_2\",\"name\":\"Bash\",\"input\":{\"command\":\"\\\"$HOME/.radin/bin/radin\\\" prompt execution t1\"}}";
    let mut s = req("r1", 1000, 50, &format!("{skill},{bash}"));
    // a second line of the same request must not open a new gap
    s += &req("r1", 1000, 60, "");
    s += &line(
        "2026-02-01",
        &format!(
            "\"type\":\"user\",\"message\":{{\"content\":[{},{}]}}",
            result("toolu_1"),
            result("toolu_2")
        ),
    );
    s += &req("r2", 1660, 10, "");
    // a smaller context after a compaction adds nothing
    s += &line(
        "2026-02-01",
        &format!(
            "\"type\":\"user\",\"message\":{{\"content\":[{}]}}",
            result("toolu_2")
        ),
    );
    s += &req("r3", 300, 10, "");
    fs::write(p.join("s1.jsonl"), s).unwrap();
    let o = go(&w, &args(&["--since", "2026-01-01"]), &no_cli);
    let rows = table(&o.1, "radin context load");
    assert_eq!(
        rows[1],
        row(&["prompt execution", "1", "1", "300", "300", "300"]),
        "{rows:?}"
    );
    assert_eq!(
        rows[2],
        row(&["skill radin-plan", "1", "1", "300", "300", "300"]),
        "{rows:?}"
    );
    assert_eq!(rows[3][1], "600", "{rows:?}");
    assert!(rows[3][2].starts_with("100.0%"), "{rows:?}");
}
