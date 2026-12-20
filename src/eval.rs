//! Replays completed tasks under two prompt renders, so a prose edit is measured on real work.
use crate::install::assets::Assets;
use crate::manifest::Manifest;
use crate::paths::Namespace;
use crate::render::{apply_tokens, render, Tokens};
use crate::{Ctx, Host, Out};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USAGE: &str = "usage: radin eval render <home>\n\
       radin eval list\n\
       radin eval run --candidate <home> [--baseline <home>] [-k N] [--limit N] [--check <cmd>] [--permission-mode <mode>] [--yes] [<id>...]\n\
render writes this binary's claude lib (or the RADIN_ASSETS tree's) into <home>/.radin/hosts/claude/lib.\n\
run replays each fixture k times per side with `claude -p` in a worktree at the task's parent commit. It spends model calls: without --yes it prints the plan only.\n";

fn usage(msg: &str) -> Out {
    (2, String::new(), format!("radin-eval: {msg}\n{USAGE}"))
}

pub fn run(c: &Ctx, args: &[String]) -> Out {
    match args.first().map(String::as_str) {
        Some("render") if args.len() == 2 => render_home(c, Path::new(&args[1])),
        Some("list") => list(c),
        Some("run") => run_eval(c, &args[1..]),
        _ => usage("unknown or incomplete verb"),
    }
}

/// The fixture `record_done` writes when a task lands with a commit.
// shortcut: the plan file is not kept, so a planned task replays unplanned; store the plan text when a replay needs it.
pub fn fixture(
    id: &str,
    commit: &str,
    category: &str,
    title: &str,
    body: &str,
    meta: &str,
) -> String {
    let all = |k: &str| -> Vec<&str> {
        meta.lines()
            .filter_map(|l| l.strip_prefix(&format!("{k}\t")))
            .collect()
    };
    json!({
        "id": id,
        "commit": commit,
        "category": category,
        "title": title,
        "body": body,
        "acceptance": all("acceptance"),
        "complexity": all("complexity").first().copied().unwrap_or(""),
    })
    .to_string()
}

fn fixtures(c: &Ctx) -> Vec<Value> {
    let dir = Namespace::locate(&c.cwd)
        .namespace_dir
        .join("state/fixtures");
    let mut v: Vec<(u64, Value)> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let t = fs::read_to_string(e.path()).ok()?;
            let j: Value = serde_json::from_str(&t).ok()?;
            let m = e.metadata().ok()?.modified().ok()?;
            Some((m.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs(), j))
        })
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v.into_iter().map(|x| x.1).collect()
}

fn s<'a>(j: &'a Value, k: &str) -> &'a str {
    j.get(k).and_then(Value::as_str).unwrap_or("")
}

fn list(c: &Ctx) -> Out {
    let f = fixtures(c);
    if f.is_empty() {
        return (
            1,
            String::new(),
            "radin-eval: no fixtures yet; a task records one when it lands with a commit\n".into(),
        );
    }
    let out: String = f
        .iter()
        .map(|j| format!("{}\t{}\t{}\n", s(j, "id"), s(j, "commit"), s(j, "title")))
        .collect();
    (0, out, String::new())
}

fn render_home(c: &Ctx, home: &Path) -> Out {
    let m = Manifest::read(&c.home.join(".radin/manifest.json"))
        .ok()
        .flatten();
    let pick = |v: Option<&String>, d: &str| match v {
        Some(x) if !x.is_empty() => x.clone(),
        _ => d.to_string(),
    };
    let lib = home.join(".radin/hosts/claude/lib");
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("radin"));
    let t = Tokens {
        host: Host::Claude,
        model_major: pick(m.as_ref().map(|m| &m.model_planning), "sonnet"),
        model_minor: pick(m.as_ref().map(|m| &m.model_factfind), "haiku"),
        effort_major: String::new(),
        effort_minor: String::new(),
        cli: format!("\"{}\"", exe.display()),
        lib_dir: lib.to_string_lossy().into_owned(),
    };
    let assets = Assets::new(c.env);
    let rules = match assets.rules("claude") {
        Ok(r) => r,
        Err(e) => return (1, String::new(), format!("radin-eval: {e}\n")),
    };
    if let Err(e) = fs::create_dir_all(&lib) {
        return (
            1,
            String::new(),
            format!("radin-eval: {}: {e}\n", lib.display()),
        );
    }
    for f in &crate::shipped::shipped().hostlib {
        let rel = format!("lib/{f}");
        let text = assets
            .lib(f)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let body = if text.is_empty() {
            text
        } else {
            match render(&text, &rel, &rules) {
                Ok(b) => b,
                Err(e) => return (1, String::new(), format!("radin-eval: {e}\n")),
            }
        };
        if let Err(e) = fs::write(lib.join(f), apply_tokens(&body, &t)) {
            return (1, String::new(), format!("radin-eval: {f}: {e}\n"));
        }
    }
    (0, format!("{}\n", lib.display()), String::new())
}

/// The STATUS word and the cost in USD from `claude -p --output-format json`.
pub fn parse_claude(stdout: &str) -> (String, f64) {
    let j: Value = serde_json::from_str(stdout.trim()).unwrap_or(Value::Null);
    let word = s(&j, "result")
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("STATUS: "))
        .and_then(|r| r.split([' ', '\u{2014}']).next())
        .unwrap_or("NONE")
        .to_string();
    let cost = j
        .get("total_cost_usd")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    (word, cost)
}

fn git(dir: &Path, a: &[&str]) -> bool {
    Command::new("git")
        .args(a)
        .current_dir(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

struct Opts {
    candidate: PathBuf,
    baseline: PathBuf,
    k: usize,
    limit: usize,
    check: String,
    mode: String,
    yes: bool,
    ids: Vec<String>,
}

fn opts(c: &Ctx, a: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        candidate: PathBuf::new(),
        baseline: c.home.clone(),
        k: 3,
        limit: 5,
        check: String::new(),
        mode: "auto".into(),
        yes: false,
        ids: vec![],
    };
    let mut it = a.iter();
    while let Some(flag) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--candidate" => o.candidate = val()?.into(),
            "--baseline" => o.baseline = val()?.into(),
            "-k" => o.k = val()?.parse().map_err(|_| "-k needs a number")?,
            "--limit" => o.limit = val()?.parse().map_err(|_| "--limit needs a number")?,
            "--check" => o.check = val()?,
            "--permission-mode" => o.mode = val()?,
            "--yes" => o.yes = true,
            x if x.starts_with('-') => return Err(format!("unknown flag {x}")),
            x => o.ids.push(x.to_string()),
        }
    }
    if o.candidate.as_os_str().is_empty() {
        return Err("run needs --candidate <home>".into());
    }
    if o.k == 0 {
        return Err("-k must be at least 1".into());
    }
    for h in [&o.candidate, &o.baseline] {
        if !h.join(".radin/hosts/claude/lib").is_dir() {
            return Err(format!(
                "{}: no rendered lib; run radin eval render {}",
                h.display(),
                h.display()
            ));
        }
    }
    Ok(o)
}

/// One trial: a worktree at the parent commit, the fixture re-filed, the prompt rendered under `home`, one `claude -p`.
fn trial(
    c: &Ctx,
    root: &Path,
    f: &Value,
    home: &Path,
    wt: &Path,
    o: &Opts,
) -> Result<(bool, f64), String> {
    let parent = format!("{}^", s(f, "commit"));
    if !git(
        root,
        &[
            "worktree",
            "add",
            "--detach",
            &wt.to_string_lossy(),
            &parent,
        ],
    ) {
        return Err(format!("git worktree add at {parent} failed"));
    }
    let mut add = vec!["backlog", "add", s(f, "category"), s(f, "title")];
    let acc: Vec<&str> = f["acceptance"]
        .as_array()
        .map_or(vec![], |v| v.iter().filter_map(Value::as_str).collect());
    for x in &acc {
        add.extend(["--acceptance", x]);
    }
    if !s(f, "complexity").is_empty() {
        add.extend(["--complexity", s(f, "complexity")]);
    }
    let r = (c.cli)(wt, &add, s(f, "body"));
    if r.0 != 0 {
        return Err(format!("backlog add: {}", r.2.trim()));
    }
    let id = r.1.trim().to_string();
    let side = Ctx {
        cwd: wt.to_path_buf(),
        home: home.to_path_buf(),
        host: Host::Claude,
        stdin: String::new(),
        env: c.env,
        cli: c.cli,
    };
    let p = crate::prompt::run(&side, &["execution".into(), id]);
    if p.0 != 0 {
        return Err(format!("prompt: {}", p.2.trim()));
    }
    let field = |k: &str| {
        p.1.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}\t")))
            .unwrap_or("")
            .to_string()
    };
    let prompt = fs::read_to_string(field("prompt")).map_err(|e| format!("prompt file: {e}"))?;
    let mut cmd = Command::new("claude");
    cmd.args([
        "-p",
        "--output-format",
        "json",
        "--permission-mode",
        &o.mode,
    ])
    .current_dir(wt)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    if !field("model").is_empty() {
        cmd.args(["--model", &field("model")]);
    }
    let mut child = cmd.spawn().map_err(|e| format!("claude: {e}"))?;
    let _ = child
        .stdin
        .take()
        .map(|mut i| i.write_all(prompt.as_bytes()));
    let out = child
        .wait_with_output()
        .map_err(|e| format!("claude: {e}"))?;
    let (word, cost) = parse_claude(&String::from_utf8_lossy(&out.stdout));
    let checked = o.check.is_empty()
        || Command::new("sh")
            .args(["-c", &o.check])
            .current_dir(wt)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
    Ok((word == "SUCCESS" && checked, cost))
}

fn run_eval(c: &Ctx, a: &[String]) -> Out {
    let o = match opts(c, a) {
        Ok(o) => o,
        Err(e) => return usage(&e),
    };
    let all = fixtures(c);
    let picked: Vec<&Value> = if o.ids.is_empty() {
        all.iter().take(o.limit).collect()
    } else {
        all.iter()
            .filter(|f| o.ids.iter().any(|i| i == s(f, "id")))
            .collect()
    };
    if picked.is_empty() {
        return (
            1,
            String::new(),
            "radin-eval: no fixture matches; radin eval list shows them\n".into(),
        );
    }
    let runs = picked.len() * 2 * o.k;
    if !o.yes {
        let mut out = format!(
            "{} fixtures x 2 sides x k={} = {runs} claude -p runs:\n",
            picked.len(),
            o.k
        );
        for f in &picked {
            let _ = writeln!(out, "- {} ({})", s(f, "id"), s(f, "commit"));
        }
        out += "Rerun with --yes to spend them.\n";
        return (0, out, String::new());
    }
    let root = Namespace::locate(&c.cwd).repo_root;
    let scratch = std::env::temp_dir().join(format!("radin-eval-{}", std::process::id()));
    let mut out = String::from("fixture\tbaseline\tcandidate\n");
    let (mut sums, mut errs) = ([(0usize, 0.0f64); 2], String::new());
    for f in &picked {
        let mut cells = Vec::new();
        for (side, home) in [&o.baseline, &o.candidate].iter().enumerate() {
            let (mut pass, mut cost) = (0, 0.0);
            for t in 0..o.k {
                let wt = scratch.join(format!("{}-{side}-{t}", s(f, "id")));
                match trial(c, &root, f, home, &wt, &o) {
                    Ok((p, usd)) => {
                        pass += usize::from(p);
                        cost += usd;
                    }
                    Err(e) => {
                        let _ = writeln!(
                            errs,
                            "radin-eval: {} side {side} trial {t}: {e}",
                            s(f, "id")
                        );
                    }
                }
                git(
                    &root,
                    &["worktree", "remove", "--force", &wt.to_string_lossy()],
                );
            }
            sums[side].0 += usize::from(pass == o.k);
            sums[side].1 += cost;
            cells.push(format!("{pass}/{} ${cost:.2}", o.k));
        }
        let _ = writeln!(out, "{}\t{}\t{}", s(f, "id"), cells[0], cells[1]);
    }
    let _ = fs::remove_dir_all(&scratch);
    let n = picked.len();
    let _ = writeln!(
        out,
        "pass^{k}: baseline {}/{n} ${:.2}, candidate {}/{n} ${:.2}",
        sums[0].0,
        sums[0].1,
        sums[1].0,
        sums[1].1,
        k = o.k
    );
    let _ = crate::telemetry::record(
        &c.cwd,
        &c.home,
        "eval",
        "run",
        &[
            format!("fixtures={n}"),
            format!("k={}", o.k),
            format!("baseline_pass={}", sums[0].0),
            format!("candidate_pass={}", sums[1].0),
        ],
    );
    (0, out, errs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_word_comes_from_the_last_status_line_of_the_result() {
        let j = r#"{"result":"did it\nSTATUS: FAILED — old\nSTATUS: SUCCESS — abc; built: x","total_cost_usd":0.42}"#;
        assert_eq!(parse_claude(j), ("SUCCESS".into(), 0.42));
        assert_eq!(parse_claude("not json"), ("NONE".into(), 0.0));
    }
}
