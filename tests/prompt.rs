#[path = "common/cli.rs"]
mod cli;
mod common;

use radin::render::{render, Rules};
use radin::{Ctx, Host, Out};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/prompt")
}

fn commit(p: &Path, args: &[&str], day: u32) {
    let date = format!("2020-01-0{day}T00:00:00Z");
    let o = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q"])
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .current_dir(p)
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
}

struct E {
    _t: tempfile::TempDir,
    home: PathBuf,
    proj: PathBuf,
    ns: PathBuf,
    host: Host,
    base: String,
}

fn render_libs(dir: &Path, host: Host) {
    let rules = Rules::embedded(host.as_str()).unwrap();
    fs::create_dir_all(dir).unwrap();
    let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("lib");
    for f in fs::read_dir(&lib).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_some_and(|e| e == "md") {
            let text = fs::read_to_string(&p).unwrap();
            let out = render(&text, &p.display().to_string(), &rules).unwrap();
            fs::write(
                dir.join(p.file_name().unwrap()),
                format!("{}\n", out.trim_end_matches('\n')),
            )
            .unwrap();
        }
    }
}

/// The repo the golden prompts were generated from by the retired bash script, built with the same commits and dates.
fn golden_repo(proj: &Path) {
    cli::git(proj, &["init", "-q", "-b", "main"]);
    fs::write(proj.join(".gitignore"), ".radin/\n").unwrap();
    cli::git(proj, &["add", ".gitignore"]);
    commit(proj, &["--allow-empty", "-m", "init"], 1);
    fs::write(proj.join("a.txt"), "1\n").unwrap();
    cli::git(proj, &["add", "a.txt"]);
    commit(proj, &["-m", "add a"], 2);
    let base = cli::git(proj, &["rev-parse", "HEAD"]);
    let ns = proj.join(".radin");
    fs::create_dir_all(ns.join("plans")).unwrap();
    fs::create_dir_all(ns.join("state/stash-claims")).unwrap();
    fs::write(ns.join("plans/t-one.head"), base.trim()).unwrap();
    fs::write(ns.join("state/stash-claims/t-one"), "x\n").unwrap();
    fs::write(proj.join("a.txt"), "2\n").unwrap();
    cli::git(proj, &["add", "a.txt"]);
    commit(proj, &["-m", "touch a"], 3);
    cli::git(proj, &["branch", "radin/t-one"]);
}

fn env(host: Host) -> E {
    static SEED: OnceLock<PathBuf> = OnceLock::new();
    let t = tempfile::tempdir().unwrap();
    let root = t.path().canonicalize().unwrap();
    let (home, proj) = (root.join("home"), root.join("proj"));
    render_libs(
        &home.join(format!(".radin/hosts/{}/lib", host.as_str())),
        host,
    );
    common::copy_seed(&SEED, golden_repo, &proj);
    let ns = proj.join(".radin");
    E {
        _t: t,
        home,
        base: fs::read_to_string(ns.join("plans/t-one.head")).unwrap(),
        proj,
        ns,
        host,
    }
}

impl E {
    fn denorm(&self, s: &str) -> String {
        s.replace("@NS@", &self.ns.to_string_lossy())
            .replace("@ROOT@", &self.proj.to_string_lossy())
    }
    fn norm(&self, s: &str) -> String {
        s.replace(&*self.ns.to_string_lossy(), "@NS@")
            .replace(&*self.proj.to_string_lossy(), "@ROOT@")
    }
    fn fixture(&self, name: &str) -> Option<String> {
        fs::read_to_string(fixtures().join("fields").join(name))
            .ok()
            .map(|t| format!("{}\n", self.denorm(&t)))
    }
    fn go_with(&self, args: &[&str], fields: &dyn Fn(&str) -> Option<String>) -> Out {
        let cli = |_: &Path, a: &[&str], _: &str| -> Out {
            assert_eq!(a[..2], ["--host", self.host.as_str()]);
            match (a[2], a[3]) {
                ("backlog", "field") => match fields(a[5]) {
                    Some(v) => (0, v, String::new()),
                    None => (1, String::new(), String::new()),
                },
                ("backlog", "files") => (0, self.fixture("files").unwrap(), String::new()),
                ("state", "gate-map") => (
                    0,
                    "radin/t-one\tabc123def456\t/wt/path\t0123456789ab\n".into(),
                    String::new(),
                ),
                ("state", "lane-gate") => (
                    0,
                    format!(
                        "main\tabc123def456\t/root\t0123456789ab\nfrom\tfedcba987654\nprevious\tlint red\nprevious\ttests red\n{}",
                        if a[4] == "eb" { "risk\thigh\n" } else { "" }
                    ),
                    String::new(),
                ),
                ("state", "steps-list" | "gate-check") => {
                    match fs::read_to_string(self.ns.join(format!("state/{}-fixture", a[3]))) {
                        Ok(t) => (0, t, String::new()),
                        Err(_) => (1, String::new(), String::new()),
                    }
                }
                ("state", "stuck") => {
                    match fs::read_to_string(self.ns.join("state/stuck-fixture")) {
                        Ok(t) => (0, t, String::new()),
                        Err(_) => (1, String::new(), String::new()),
                    }
                }
                ("state", "leftovers") => {
                    (0, "base\tmain\nbranch\tradin/t-one\n".into(), String::new())
                }
                ("backlog", "list") => (
                    0,
                    "t-one\x1ffix\x1ft\x1ftasks/ea/t-one.md\n".into(),
                    String::new(),
                ),
                ("state", "deps-check") => {
                    match fs::read_to_string(self.ns.join("state/deps-fixture")) {
                        Ok(t) => (0, t, String::new()),
                        Err(_) => (1, String::new(), "unresolved\n".into()),
                    }
                }
                ("state", "task-dir") => (0, format!("{}\n", self.proj.display()), String::new()),
                ("state", "task-lane") => (
                    0,
                    fs::read_to_string(self.ns.join("state/lane-fixture")).unwrap_or_default(),
                    String::new(),
                ),
                _ => (1, String::new(), format!("unexpected {a:?}\n")),
            }
        };
        let h = self.home.to_string_lossy().into_owned();
        let envf = move |k: &str| (k == "HOME").then(|| h.clone());
        let c = Ctx {
            cwd: self.proj.clone(),
            home: self.home.clone(),
            host: self.host,
            stdin: String::new(),
            env: &envf,
            cli: &cli,
        };
        let a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        radin::prompt::run(&c, &a)
    }
    fn go(&self, args: &[&str]) -> Out {
        self.go_with(args, &|n| self.fixture(n))
    }
    fn prompt_of(&self, out: &Out) -> String {
        assert_eq!(out.0, 0, "{}", out.2);
        let path = out
            .1
            .lines()
            .find_map(|l| l.strip_prefix("prompt\t"))
            .unwrap();
        fs::read_to_string(path).unwrap()
    }
}

fn golden(host: Host) {
    let e = env(host);
    let h = host.as_str();
    let cases: [(&str, &[&str]); 5] = [
        ("execution", &["execution", "t-one"]),
        ("debug", &["debug", "t-one", "the failure reason"]),
        ("factfind", &["factfind", "t-one", "the question?"]),
        ("gate", &["gate"]),
        ("merge", &["merge", "radin/t-one"]),
    ];
    for (kind, args) in cases {
        let out = e.go(args);
        let got = e.norm(&e.prompt_of(&out));
        let want = fs::read_to_string(fixtures().join(format!("{h}-{kind}.txt"))).unwrap();
        if got != want && std::env::var_os("GOLDEN_UPDATE").is_some() {
            fs::write(fixtures().join(format!("{h}-{kind}.txt")), &got).unwrap();
        } else if got != want {
            let (g, w): (Vec<&str>, Vec<&str>) = (got.lines().collect(), want.lines().collect());
            let i = g
                .iter()
                .zip(&w)
                .position(|(a, b)| a != b)
                .unwrap_or(g.len().min(w.len()));
            panic!(
                "{h} {kind} differs from its golden prompt at line {}: got {:?}, want {:?}",
                i + 1,
                g.get(i),
                w.get(i)
            );
        }
    }
}

#[test]
fn claude_prompts_match_the_golden_files() {
    golden(Host::Claude);
}

#[test]
fn agents_prompts_match_the_golden_files() {
    golden(Host::Agents);
}

#[test]
fn the_dispatch_lines_follow_the_host() {
    let e = env(Host::Claude);
    let out = e.go(&["factfind", "t-one", "q"]);
    let keys: Vec<&str> = out
        .1
        .lines()
        .map(|l| l.split('\t').next().unwrap())
        .collect();
    assert_eq!(keys, ["model", "effort", "name", "prompt"]);
    let text = e.prompt_of(&out);
    assert!(text.contains("ToolSearch") && text.contains("Monitor"));
    assert_eq!(
        out.1.lines().last().unwrap(),
        format!("prompt\t{}/state/prompts/t-one-factfind.md", e.ns.display())
    );
    let a = env(Host::Agents);
    let out = a.go(&["factfind", "t-one", "q"]);
    let keys: Vec<&str> = out
        .1
        .lines()
        .map(|l| l.split('\t').next().unwrap())
        .collect();
    assert_eq!(keys, ["name", "prompt"]);
    let text = a.prompt_of(&out);
    for banned in ["<!-- host", "Monitor", "Workflow", "ToolSearch"] {
        assert!(!text.contains(banned), "{banned}");
    }
}

#[test]
fn the_printed_name_fits_the_agent_tool_limit() {
    let e = env(Host::Claude);
    let long = "task-next-prints-an-agent-name-of-at-most-64-characters";
    let fields = |n: &str| {
        if n == "TASK_ID" {
            Some(format!("{long}\n"))
        } else {
            e.fixture(n)
        }
    };
    let name = |o: &Out| {
        o.1.lines()
            .find_map(|l| l.strip_prefix("name\t"))
            .unwrap()
            .to_string()
    };
    let out = e.go_with(&["execution", long], &fields);
    assert_eq!(
        name(&out),
        "radin-execution-task-next-prints-an-agent-name-of-a-8cc2578f1436"
    );
    assert_eq!(name(&e.go(&["gate"])), "radin-gate");
    assert_eq!(name(&e.go(&["merge", "radin/t-one"])), "radin-merge");
    assert_eq!(
        name(&e.go(&["factfind", "t-one", "q"])),
        "radin-factfind-t-one"
    );
}

#[test]
fn a_task_gets_one_attempt_on_the_model_of_its_level_on_claude_and_none_on_agents() {
    let sized = |e: &E, level: &str| {
        e.go_with(&["execution", "t-one"], &|n| {
            if n == "COMPLEXITY" {
                Some(format!("{level}\n"))
            } else {
                e.fixture(n)
            }
        })
    };
    let low = |e: &E| sized(e, "low");
    let e = env(Host::Claude);
    let out = low(&e);
    let default = e.go(&["execution", "t-one"]);
    assert!(default.1.starts_with("model\tRADIN_MODEL_EXECUTION\n"));
    assert!(out.1.starts_with("model\tRADIN_MODEL_LOW\n"));
    assert!(sized(&e, "medium")
        .1
        .starts_with("model\tRADIN_MODEL_MEDIUM\n"));
    assert_eq!(sized(&e, "high").1, default.1);
    let stuck = e.ns.join("state/stuck-fixture");
    fs::write(&stuck, "t-one-b\t2\t\nt-one\t1\t\n").unwrap();
    assert!(low(&e).1.starts_with("model\tRADIN_MODEL_LOW\n"));
    fs::write(&stuck, "t-one\t2\t\n").unwrap();
    assert_eq!(low(&e).1, default.1);
    let a = env(Host::Agents);
    let out = low(&a);
    assert_eq!(out.0, 0);
    assert_eq!(
        out.1
            .lines()
            .map(|l| l.split('\t').next().unwrap())
            .collect::<Vec<_>>(),
        ["name", "prompt"]
    );
}

#[test]
fn the_installed_layout_falls_back_to_the_flat_lib_directory() {
    let e = env(Host::Claude);
    let hosts = e.home.join(".radin/hosts");
    fs::rename(hosts.join("claude/lib"), e.home.join(".radin/lib")).unwrap();
    fs::remove_dir_all(&hosts).unwrap();
    let out = e.go(&["execution", "t-one"]);
    assert_eq!(out.0, 0, "{}", out.2);
}

#[test]
fn a_claude_template_without_a_model_line_fails() {
    let e = env(Host::Claude);
    let t = e
        .home
        .join(".radin/hosts/claude/lib/radin-prompt-factfind.md");
    let text = fs::read_to_string(&t).unwrap();
    let kept: String = text
        .lines()
        .filter(|l| !l.starts_with("`model: \""))
        .map(|l| format!("{l}\n"))
        .collect();
    fs::write(&t, kept).unwrap();
    let out = e.go(&["factfind", "t-one", "q"]);
    assert_eq!(out.0, 1);
    assert_eq!(
        out.2,
        format!("radin-prompt: no model line in {}\n", t.display())
    );
}

#[test]
fn prompt_sync_renders_the_lane_and_base() {
    let e = env(Host::Claude);
    let out = e.go(&["sync", "t-one"]);
    assert_eq!(
        out.1.lines().find_map(|l| l.strip_prefix("name\t")),
        Some("radin-sync")
    );
    let text = e.prompt_of(&out);
    assert!(
        text.contains(&format!("Work only in {}", e.proj.display())),
        "{text}"
    );
    assert!(text.contains("lane ea"), "{text}");
    assert!(text.contains("merge of main into"), "{text}");
    for token in ["SYNC_DIR", "SYNC_BASE", "SYNC_LANE", "LEAF_CONTRACT"] {
        assert!(!text.contains(token), "{token} left in {text}");
    }
    assert_eq!(e.go(&["sync"]).0, 1);
    fs::write(e.ns.join("state/lane-fixture"), "ea.2\n").unwrap();
    let text = e.prompt_of(&e.go(&["sync", "t-one"]));
    assert!(text.contains("lane ea.2"), "{text}");
    assert!(text.contains("merge of main into"), "{text}");
}

#[test]
fn prompt_sync_lane_renders_the_epic_dir() {
    let e = env(Host::Claude);
    let out = e.go(&["sync", "--lane", "ea", "/tmp/x"]);
    assert_eq!(out.0, 0, "{}", out.2);
    let text = e.prompt_of(&out);
    assert!(
        text.contains("Work only in /tmp/x, the worktree of lane ea"),
        "{text}"
    );
    assert!(text.contains("completed-show"), "{text}");
    let text = e.prompt_of(&e.go(&["sync", "--lane", "ea.1", "/tmp/x"]));
    assert!(text.contains("merge of main into"), "{text}");
    for token in ["SYNC_DIR", "SYNC_LANE"] {
        assert!(!text.contains(token), "{token} left in {text}");
    }
    assert_eq!(e.go(&["sync", "--lane", "ea"]).0, 1);
}

#[test]
fn prompt_gate_lane_renders_the_root_map_line_and_the_earlier_failures() {
    let e = env(Host::Claude);
    let out = e.go(&["gate", "--lane", "ea"]);
    assert_eq!(out.0, 0, "{}", out.2);
    let text = e.prompt_of(&out);
    assert!(
        text.contains("main\tabc123def456\t/root\t0123456789ab\n"),
        "{text}"
    );
    assert!(
        text.contains("An earlier run on this tip failed: lint red; tests red. Fix forward"),
        "{text}"
    );
    assert!(!text.contains("Review: read"), "{text}");
    assert!(text.contains("also fails at fedcba987654"), "{text}");
    assert!(
        text.contains("git diff --name-only fedcba987654 abc123def456"),
        "{text}"
    );
    assert!(!text.contains("full test suite, lint"), "{text}");
    for token in [
        "GATE_MAP",
        "GATE_PREVIOUS",
        "GATE_REVIEW",
        "GATE_FROM",
        "GATE_LANE",
        "GATE_TIP",
    ] {
        assert!(!text.contains(token), "{token} left in {text}");
    }
    assert!(
        !text.contains("File each red check you could not fix"),
        "{text}"
    );
    let session = e.prompt_of(&e.go(&["gate"]));
    assert!(!session.contains("An earlier run"));
    assert!(!session.contains("also fails at"), "{session}");
    assert!(session.contains("full test suite, lint"), "{session}");
    assert!(!session.contains("git diff --name-only"), "{session}");
    assert!(
        session.contains("File each red check you could not fix"),
        "{session}"
    );
    fs::write(e.ns.join("state/gate-reviewed"), "").unwrap();
    let close = e.prompt_of(&e.go(&["gate"]));
    assert!(close.contains("full test suite, lint"), "{close}");
    assert!(close.contains("waits for the next batch"), "{close}");
    assert!(!close.contains("Review: read"), "{close}");
    assert!(!close.contains("; filed <id>"), "{close}");
    assert!(
        session.contains("Do the review at the end of this prompt first"),
        "{session}"
    );
    assert!(session.contains("; filed <id>"), "{session}");
    assert_eq!(e.go(&["gate", "--lane"]).0, 1);
}

#[test]
fn prompt_gate_lane_reviews_a_high_risk_lane() {
    let e = env(Host::Claude);
    let high = e.prompt_of(&e.go(&["gate", "--lane", "eb"]));
    let out = e.go(&["gate", "--lane", "eb"]);
    assert!(
        out.1.starts_with("model\tRADIN_MODEL_EXECUTION\n"),
        "{}",
        out.1
    );
    assert!(high.contains("Review: read"), "{high}");
    assert!(!high.contains("Do the review at the end"), "{high}");
    assert!(high.contains("state pattern-seen"), "{high}");
}

#[test]
fn bad_input_exits_1_with_a_reason() {
    let e = env(Host::Claude);
    let err = |args: &[&str]| {
        let o = e.go(args);
        assert_eq!((o.0, o.1.as_str()), (1, ""), "{args:?}");
        o.2
    };
    assert!(err(&[]).starts_with("radin-prompt: usage: radin prompt"));
    assert!(err(&["planning"]).starts_with("radin-prompt: usage: radin prompt"));
    assert_eq!(
        err(&["bogus", "t-one"]),
        "radin-prompt: unknown prompt kind: bogus\n"
    );
    assert_eq!(
        err(&["debug", "t-one"]),
        "radin-prompt: the debug prompt needs the failure reason as its third argument\n"
    );
    assert_eq!(
        err(&["factfind", "t-one"]),
        "radin-prompt: the factfind prompt needs the question as its third argument\n"
    );
    assert_eq!(err(&["merge"]), "radin-prompt: usage: merge <branch>...\n");
    assert_eq!(
        err(&["merge", "nope"]),
        "radin-prompt: no such branch: nope\n"
    );
    let o = e.go_with(&["execution", "zzz"], &|_| None);
    assert_eq!(o.2, "radin-prompt: no backlog task matches: zzz\n");
    let o = e.go_with(&["execution", "t-one"], &|n| {
        if n == "TASK_BODY" {
            None
        } else {
            e.fixture(n)
        }
    });
    assert!(o
        .2
        .starts_with("radin-prompt: task file is empty or missing: "));
    fs::remove_file(e.home.join(".radin/hosts/claude/lib/radin-prompt-merge.md")).unwrap();
    assert!(err(&["merge", "radin/t-one"]).contains("no template file: "));
}

#[test]
fn a_stale_plan_names_the_commits_that_touched_its_files() {
    let e = env(Host::Claude);
    let text = e.prompt_of(&e.go(&["execution", "t-one"]));
    let short = cli::git(&e.proj, &["log", "-1", "--format=%h", "HEAD"]);
    assert!(
        text.contains(&format!("{} touch a | files: a.txt", short.trim())),
        "{}",
        e.base
    );
}

#[test]
fn an_unresolved_dependency_stops_the_execution_prompt() {
    let e = env(Host::Claude);
    fs::write(e.ns.join("state/BACKLOG_STEPS.json"), "[]\n").unwrap();
    let o = e.go(&["execution", "t-one"]);
    assert_eq!(o.0, 1);
    assert!(
        o.2.starts_with("radin-prompt: dependency of t-one is unresolved"),
        "{}",
        o.2
    );
}

#[test]
fn a_plan_first_prompt_names_the_unmerged_branch_of_a_done_dependency() {
    let e = env(Host::Claude);
    fs::write(e.ns.join("state/BACKLOG_STEPS.json"), "").unwrap();
    cli::git(&e.proj, &["switch", "-q", "-c", "radin/floor", &e.base]);
    fs::write(e.proj.join("floor.lua"), "x\n").unwrap();
    cli::git(&e.proj, &["add", "floor.lua"]);
    commit(&e.proj, &["-m", "floor"], 4);
    let lane = cli::git(&e.proj, &["rev-parse", "--short=12", "HEAD"]);
    cli::git(&e.proj, &["switch", "-q", "main"]);
    let main = cli::git(&e.proj, &["rev-parse", "--short=12", "HEAD"]);
    let deps = e.ns.join("state/deps-fixture");

    let plan_first = || {
        e.prompt_of(&e.go_with(&["execution", "t-one"], &|n| match n {
            "PLAN_PATHS" => None,
            "PLANNING" => Some("needed\n".into()),
            _ => e.fixture(n),
        }))
    };
    fs::write(&deps, format!("t-floor\t{}\n", lane.trim())).unwrap();
    let text = plan_first();
    assert!(text.contains("t-floor"), "{text}");
    assert!(text.contains("is on radin/floor"), "{text}");
    assert!(text.contains("never\n   by checkout or merge"), "{text}");
    assert!(!text.contains("PLAN_BASE"), "{text}");

    fs::write(&deps, format!("t-floor\t{}\n", main.trim())).unwrap();
    let text = plan_first();
    assert!(!text.contains("Work a dependency left"), "{text}");
}

#[test]
fn a_flagged_task_settles_its_approach_and_writes_no_plan_file() {
    let e = env(Host::Claude);
    let render = |planning: bool| {
        let out = e.go_with(&["execution", "t-one"], &|n| match n {
            "PLAN_PATHS" => None,
            "PLANNING" if planning => Some("needed\n".into()),
            _ => e.fixture(n),
        });
        e.prompt_of(&out)
    };
    let flagged = render(true);
    assert!(
        flagged.contains("This task has an open approach."),
        "{flagged}"
    );
    assert!(!flagged.contains("/radin-plan"), "{flagged}");
    assert!(!flagged.contains("This task has no plan"), "{flagged}");
    let plain = render(false);
    assert!(plain.contains("This task has no plan"), "{plain}");
    assert!(!plain.contains("open approach"), "{plain}");
}

#[test]
fn an_owed_dependency_adds_the_owed_block_to_the_execution_prompt() {
    let e = env(Host::Claude);
    fs::write(e.ns.join("state/BACKLOG_STEPS.json"), "").unwrap();
    let deps = e.ns.join("state/deps-fixture");

    fs::write(&deps, "t-floor\tabc1234\towed\tdevice run\n").unwrap();
    let text = e.prompt_of(&e.go(&["execution", "t-one"]));
    assert!(
        text.contains("t-floor (abc1234) leaves unverified: device run"),
        "{text}"
    );

    fs::write(&deps, "t-floor\tabc1234\n").unwrap();
    let text = e.prompt_of(&e.go(&["execution", "t-one"]));
    assert!(!text.contains("Owed check"), "{text}");
}

#[test]
fn a_leaf_hands_shared_checks_over_only_when_the_run_has_other_work() {
    let e = env(Host::Claude);
    let render = |steps: &str| {
        fs::write(e.ns.join("state/steps-list-fixture"), steps).unwrap();
        e.prompt_of(&e.go(&["execution", "t-one"]))
    };
    let alone = render("t-one\t1\tin_progress\t1\t\nt-two\t2\texcluded\t0\t\n");
    assert!(!alone.contains("state gate-check"), "{alone}");
    assert!(alone.contains("a plan or a repo rule"), "{alone}");
    let shared = render("t-one\t1\tin_progress\t1\t\nt-two\t2\tpending\t0\t\n");
    assert!(shared.contains("state gate-check \"t-one\""), "{shared}");
    assert!(
        !shared.contains("a plan or a repo rule\n     demands"),
        "{shared}"
    );
}

#[test]
fn the_session_gate_prompt_lists_the_handed_checks() {
    let e = env(Host::Claude);
    let row = "make render\tt-one\tthe ship draws\n";
    fs::write(e.ns.join("state/gate-check-fixture"), row).unwrap();
    let session = e.prompt_of(&e.go(&["gate"]));
    assert!(session.contains(row), "{session}");
    let lane = e.prompt_of(&e.go(&["gate", "--lane", "ea"]));
    assert!(!lane.contains("make render"), "{lane}");
}
