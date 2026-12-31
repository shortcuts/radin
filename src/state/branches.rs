use super::git::{branch_worktree, dirty_files, g};
use super::store::{self, get, may_hold, num, read_lines};
use super::{arg, die, mkdir, write, S};
use crate::backlog::{Fail, Io, R};
use std::fmt::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn task_dir_verb(s: &S, a: &[String], io: &mut Io) -> R {
    if arg(a, 0).is_empty() {
        return Err(die("usage: task-dir <id>"));
    }
    let _ = writeln!(io.out, "{}", s.task_dir(arg(a, 0)).display());
    Ok(0)
}

pub fn task_lane_verb(s: &S, a: &[String], io: &mut Io) -> R {
    if arg(a, 0).is_empty() {
        return Err(die("usage: task-lane <id>"));
    }
    let lane = s.task_lane(arg(a, 0));
    if !lane.is_empty() {
        let _ = writeln!(io.out, "{lane}");
    }
    Ok(0)
}

pub fn dirty_check(s: &S, io: &mut Io) -> R {
    io.out.push_str(
        &g(
            &s.c.cwd,
            &["status", "--porcelain", "--", ".", ":(exclude).radin"],
        )
        .unwrap_or_default(),
    );
    Ok(0)
}

pub fn session_set(s: &S, a: &[String]) -> R {
    let v = arg(a, 0);
    if v.is_empty() || a.len() > 1 {
        return Err(die("usage: session-set <yes|no>"));
    }
    if !s.state.is_dir() {
        return Err(die(format!("no state dir: {}", s.state.display())));
    }
    if !matches!(v, "yes" | "no") {
        return Err(die(format!("mode must be yes|no, got: {v}")));
    }
    write(
        s,
        "session.json",
        &format!(
            "{}\n",
            store::line(&[("parallel", serde_json::json!(v == "yes"))])
        ),
    );
    s.journal("session", "", &format!("parallel={v}"));
    Ok(0)
}

pub fn session_get(s: &S, io: &mut Io) -> R {
    let _ = writeln!(
        io.out,
        "parallel\t{}",
        if s.session_parallel() { "yes" } else { "no" }
    );
    Ok(0)
}

const GATE_CHECKS: &str = "gate-checks";

fn gate_check_rows(s: &S) -> Vec<(String, String, String)> {
    s.read(GATE_CHECKS)
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t').map(String::from);
            Some((f.next()?, f.next()?, f.next()?))
        })
        .collect()
}

/// True when task `id` left `criterion` to the session gate.
pub(super) fn handed_over(s: &S, id: &str, criterion: &str) -> bool {
    gate_check_rows(s)
        .iter()
        .any(|(_, i, what)| i == id && what.starts_with(criterion))
}

/// `(command, task, what must hold)` per check of a landed task, equal commands together.
pub(super) fn gate_checks(s: &S) -> Vec<(String, String, String)> {
    let mut rows = gate_check_rows(s);
    rows.retain(|(_, id, _)| s.completed_get(id).is_some());
    let first: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    rows.sort_by_key(|r| first.iter().position(|c| *c == r.0));
    rows
}

pub fn gate_check(s: &S, a: &[String], io: &mut Io) -> R {
    if a.is_empty() {
        let rows = gate_checks(s);
        for (command, id, what) in &rows {
            let _ = writeln!(io.out, "{command}\t{id}\t{what}");
        }
        return Ok(i32::from(rows.is_empty()));
    }
    let flat = |i: usize| arg(a, i).split_whitespace().collect::<Vec<_>>().join(" ");
    let (id, command, what) = (arg(a, 0), flat(1), flat(2));
    if command.is_empty() || what.is_empty() || a.len() > 3 {
        return Err(die(
            "usage: gate-check [<id> \"<command>\" \"<what must hold>\"]",
        ));
    }
    if s.find_row(id).is_none() {
        return Err(die(format!("no backlog task matches: {id}")));
    }
    let row = (command, id.to_string(), what);
    if !gate_check_rows(s).contains(&row) {
        let line = format!("{}\t{}\t{}\n", row.0, row.1, row.2);
        store::append(&s.state.join(GATE_CHECKS), &line);
        s.journal("gate-check", id, &format!("{}: {}", row.0, row.2));
    }
    Ok(0)
}

pub fn gate_done(s: &S) -> R {
    s.rm(GATE_CHECKS);
    s.touch("gate-done");
    s.journal("gate-done", "", "");
    Ok(0)
}

pub fn gate_fix(s: &S, a: &[String]) -> R {
    if a.is_empty() {
        return Err(die("usage: gate-fix <hash>..."));
    }
    if !s.state.is_dir() {
        return Err(die(format!("no state dir: {}", s.state.display())));
    }
    let mut fixes = String::new();
    for rev in a {
        let short = s.gt(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "--short=12",
            &format!("{rev}^{{commit}}"),
        ]);
        if short.is_empty() {
            return Err(die(format!("not a commit: {rev}")));
        }
        fixes += &format!("{short}\n");
    }
    store::append(&s.state.join("gate-fixes"), &fixes);
    s.journal("gate-fix", "", &a.join(" "));
    Ok(0)
}

pub fn gate_filed(s: &S, a: &[String]) -> R {
    if a.is_empty() {
        return Err(die("usage: gate-filed <id>..."));
    }
    if s.steps.is_file() && s.exists("gate-reviewed") {
        return Err(die("the gate's review round is already used"));
    }
    append_steps(s, a)?;
    s.touch("gate-reviewed");
    s.journal("gate-filed", "", &a.join(" "));
    Ok(0)
}

/// Queues entries created mid-session; a second `steps-init` would reset the session baseline.
pub fn step_add(s: &S, a: &[String]) -> R {
    if a.is_empty() {
        return Err(die("usage: step-add <id>..."));
    }
    let steps = read_lines(&s.steps);
    if let Some(id) = a
        .iter()
        .find(|id| steps.iter().any(|l| &get(l, "id") == *id))
    {
        return Err(die(format!("already a step: {id}")));
    }
    append_steps(s, a)?;
    s.journal("step-add", "", &a.join(" "));
    Ok(0)
}

fn append_steps(s: &S, a: &[String]) -> Result<(), Fail> {
    if !s.steps.is_file() {
        return Err(die(format!("no state file: {}", s.steps.display())));
    }
    let mut next = read_lines(&s.steps)
        .iter()
        .map(|l| num(l, "order"))
        .max()
        .unwrap_or(0);
    for id in a {
        if s.field(id, "TASK_ID").is_err() {
            return Err(die(format!("no backlog task matches: {id}")));
        }
        next += 1;
        let deps = s.find_deps(id);
        store::append(
            &s.steps,
            &format!(
                "{}\n",
                store::entry_json(id, next, "pending", "", &deps, 0, 0, "")
            ),
        );
    }
    Ok(())
}

fn completed_after_baseline(s: &S) -> Vec<String> {
    let base = num(&s.read("baseline.json"), "completed_count") as usize;
    read_lines(&s.completed).into_iter().skip(base).collect()
}

pub fn session_commits(s: &S) -> Option<String> {
    let mut out: Vec<String> = completed_after_baseline(s)
        .iter()
        .map(|l| get(l, "commit"))
        .filter(|h| !h.is_empty())
        .collect();
    let fixes = s.read("gate-fixes");
    if !fixes.is_empty() {
        out.push(fixes.trim_end_matches('\n').to_string());
    }
    if out.is_empty() {
        return None;
    }
    let mut seen: Vec<String> = Vec::new();
    for l in out.join("\n").lines() {
        if !seen.iter().any(|x| x == l) {
            seen.push(l.to_string());
        }
    }
    Some(seen.join("\n"))
}

pub fn session_commits_verb(s: &S, io: &mut Io) -> R {
    match session_commits(s) {
        Some(t) => {
            let _ = writeln!(io.out, "{t}");
            Ok(0)
        }
        None => Ok(1),
    }
}

/// The first branch whose history holds `commit`; each branch's sorted history is read once.
fn holder(s: &S, history: &mut [(String, Vec<String>)], commit: &str) -> String {
    for (b, hashes) in history {
        if hashes.is_empty() {
            *hashes = s
                .gt(&["rev-list", &format!("refs/heads/{b}")])
                .lines()
                .map(String::from)
                .collect();
            hashes.sort();
        }
        let i = hashes.partition_point(|h| h.as_str() < commit);
        if hashes.get(i).is_some_and(|h| h.starts_with(commit)) {
            return b.clone();
        }
    }
    String::new()
}

/// Tasks done after this session's review, and after its last full checks.
pub(super) fn landed_after_gate(s: &S) -> (Vec<String>, Vec<String>) {
    let lines = s.journal_lines();
    let at = |e: &str, l: &str| get(l, "event") == e;
    let start = lines.iter().rposition(|l| at("steps-init", l)).unwrap_or(0);
    let run = &lines[start..];
    let done = |gate: Option<usize>| {
        let mut ids: Vec<String> = run[gate.map_or(run.len(), |i| i + 1)..]
            .iter()
            .filter(|l| at("done", l))
            .map(|l| get(l, "id"))
            .collect();
        ids.dedup();
        ids
    };
    (
        done(
            run.iter()
                .position(|l| at("gate-filed", l) || at("gate-done", l)),
        ),
        done(run.iter().rposition(|l| at("gate-done", l))),
    )
}

pub fn gate_map(s: &S, io: &mut Io) -> R {
    let Some(commits) = session_commits(s) else {
        return Ok(1);
    };
    if s.exists("gate-done") && landed_after_gate(s).1.is_empty() {
        return Ok(1);
    }
    let mut map: Vec<(String, String)> = Vec::new();
    for l in completed_after_baseline(s) {
        if !get(&l, "branch").is_empty() && !get(&l, "commit").is_empty() {
            map.push((get(&l, "commit"), get(&l, "branch")));
        }
    }
    let worktrees = s.gt(&["worktree", "list", "--porcelain"]);
    let mut seen: Vec<String> = Vec::new();
    let mut history: Vec<(String, Vec<String>)> = s
        .gt(&["for-each-ref", "--format=%(refname:short)", "refs/heads"])
        .lines()
        .map(|b| (b.to_string(), Vec::new()))
        .collect();
    for chash in commits.lines() {
        let mut branch = map
            .iter()
            .find(|(h, _)| h == chash)
            .map(|(_, b)| b.clone())
            // A merged lane drops its branch, so its commit is found on the base.
            .filter(|b| s.branch_exists(b))
            .unwrap_or_default();
        if branch.is_empty() {
            branch = holder(s, &mut history, chash);
        }
        if branch.is_empty() {
            branch = "HEAD".into();
        }
        if seen.contains(&branch) {
            continue;
        }
        seen.push(branch.clone());
        let tip = s.gt(&["rev-parse", "--short=12", &branch]);
        if tip.is_empty() {
            continue;
        }
        let wt = branch_worktree(&worktrees, &branch);
        let wt = if wt.is_empty() {
            s.root.display().to_string()
        } else {
            wt
        };
        let _ = writeln!(io.out, "{branch}\t{tip}\t{wt}\t{chash}");
    }
    Ok(0)
}

pub(super) fn last_event(s: &S, id: &str, events: &[&str]) -> Option<String> {
    s.journal_lines()
        .iter()
        .filter(|l| may_hold(l, id) && get(l, "id") == id)
        .map(|l| get(l, "event"))
        .rfind(|e| events.contains(&e.as_str()))
}

fn worktree_blocks(porcelain: &str) -> Vec<Vec<&str>> {
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    for l in porcelain.lines() {
        if l.is_empty() {
            if !cur.is_empty() {
                blocks.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(l);
        }
    }
    if !cur.is_empty() {
        blocks.push(cur);
    }
    blocks
}

fn patch_id(dir: &Path, commit: &str) -> String {
    let Some(diff) = g(dir, &["diff-tree", "-p", commit]) else {
        return String::new();
    };
    let Ok(mut child) = Command::new("git")
        .args(["patch-id", "--stable"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return String::new();
    };
    if let Some(mut si) = child.stdin.take() {
        use std::io::Write as _;
        let _ = si.write_all(diff.as_bytes());
    }
    let out = child
        .wait_with_output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    out.split(' ').next().unwrap_or("").trim().to_string()
}

pub fn leftovers(s: &S, io: &mut Io) -> R {
    let base = s.resolve_base();
    if base.is_empty() {
        return Err(die("no base branch"));
    }
    let porcelain = s.gt(&["worktree", "list", "--porcelain"]);
    let blocks = worktree_blocks(&porcelain);
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut keys: Vec<(String, Vec<String>)> = Vec::new();
    let mut key_add = |key: String, b: &str| {
        if let Some((_, v)) = keys.iter_mut().find(|(k, _)| *k == key) {
            if !v.iter().any(|x| x == b) {
                v.push(b.to_string());
            }
        } else {
            keys.push((key, vec![b.to_string()]));
        }
    };
    for b in s.radin_branches() {
        let cherry = s.gt(&["cherry", &base, &b]);
        let ahead = cherry.lines().filter(|l| l.starts_with('+')).count();
        if ahead == 0 {
            continue;
        }
        let want = format!("branch refs/heads/{b}");
        let blk = blocks.iter().find(|bl| bl.contains(&want.as_str()));
        let wpath = blk
            .and_then(|bl| bl.iter().find_map(|l| l.strip_prefix("worktree ")))
            .unwrap_or("");
        let prunable = blk.is_some_and(|bl| bl.iter().any(|l| l.starts_with("prunable")));
        let (wp, state) = if wpath.is_empty() {
            ("-", "none")
        } else if prunable {
            (wpath, "prunable")
        } else if !dirty_files(Path::new(wpath)).is_empty() {
            (wpath, "dirty")
        } else {
            (wpath, "clean")
        };
        let status = last_event(
            s,
            b.trim_start_matches("radin/"),
            &["done-unmerged", "done", "unproven", "failed"],
        )
        .unwrap_or_else(|| "none".into());
        rows.push((b.clone(), format!("{b}\t{ahead}\t{wp}\t{state}\t{status}")));
        for c in s.gt(&["rev-list", &format!("{base}..{b}")]).lines() {
            key_add(format!("s:{}", s.gt(&["log", "-1", "--format=%s", c])), &b);
            let pid = patch_id(&s.root, c);
            if !pid.is_empty() {
                key_add(format!("p:{pid}"), &b);
            }
        }
    }
    let mut parts: Vec<String> = Vec::new();
    for (b, row) in &rows {
        let mut others: Vec<&str> = Vec::new();
        for (_, brs) in keys.iter().filter(|(_, brs)| brs.contains(b)) {
            for o in brs.iter().filter(|o| *o != b) {
                if !others.contains(&o.as_str()) {
                    others.push(o);
                }
            }
        }
        let o = if others.is_empty() {
            "-".to_string()
        } else {
            others.join(",")
        };
        parts.push(format!("branch\t{row}\t{o}"));
    }
    let mut stashes: Vec<String> = Vec::new();
    for l in radin_batch_stashes(s) {
        let (h, msg) = l.split_once('\t').unwrap_or((&l, ""));
        let id = msg
            .rfind("before task ")
            .map_or("-", |i| &msg[i + "before task ".len()..]);
        stashes.push(format!(
            "stash\t{h}\t{}\t{msg}",
            if id.is_empty() { "-" } else { id }
        ));
    }
    let root = blocks
        .first()
        .and_then(|b| b[0].strip_prefix("worktree "))
        .unwrap_or("");
    let mut foreign: Vec<String> = Vec::new();
    for bl in blocks.iter().skip(1) {
        let w = bl
            .iter()
            .find_map(|l| l.strip_prefix("worktree "))
            .unwrap_or("");
        let br = bl
            .iter()
            .find_map(|l| l.strip_prefix("branch "))
            .unwrap_or("");
        let own = br
            .strip_prefix("refs/heads/radin/")
            .is_some_and(|id| w == format!("{root}-{id}"));
        if !own {
            let name =
                br.strip_prefix("refs/heads/")
                    .unwrap_or(if br.is_empty() { "-" } else { br });
            foreign.push(format!("foreign\t{w}\t{name}"));
        }
    }
    if parts.is_empty() && stashes.is_empty() && foreign.is_empty() {
        return Ok(1);
    }
    let _ = writeln!(io.out, "base\t{base}");
    for l in parts.iter().chain(&stashes).chain(&foreign) {
        let _ = writeln!(io.out, "{l}");
    }
    Ok(0)
}

fn radin_batch_stashes(s: &S) -> Vec<String> {
    s.gt(&["stash", "list", "--format=%H%x09%gs"])
        .lines()
        .filter(|l| l.contains("radin-batch: "))
        .map(String::from)
        .collect()
}

fn triaged(s: &S, h: &str) -> Vec<String> {
    s.journal_lines()
        .into_iter()
        .filter(|l| get(l, "event") == "stash-triage" && get(l, "detail") == h)
        .collect()
}

pub fn stash_triage(s: &S, io: &mut Io) -> R {
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut left = 0;
    for l in radin_batch_stashes(s) {
        let h = l.split('\t').next().unwrap_or("").to_string();
        let t = triaged(s, &h);
        if t.iter().any(|x| !get(x, "id").is_empty()) {
            continue;
        }
        left += 1;
        if !t.is_empty() {
            continue;
        }
        for p in s
            .gt(&["stash", "show", "--include-untracked", "--name-only", &h])
            .lines()
        {
            rows.push((h.clone(), p.to_string()));
        }
    }
    if left == 0 {
        return Ok(0);
    }
    let mut seen: Vec<(String, String)> = Vec::new();
    for l in s.bl_ok(&["list"]).unwrap_or_default().lines() {
        let id = l.split('\u{1f}').next().unwrap_or("");
        let mut hay = s
            .field(id, "TASK_FILE")
            .ok()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .unwrap_or_default();
        hay += &s.bl_ok(&["files", id]).unwrap_or_default();
        for (h, p) in rows.iter().filter(|(_, p)| !p.is_empty()) {
            if seen.iter().any(|(sh, si)| sh == h && si == id) || !hay.contains(p.as_str()) {
                continue;
            }
            seen.push((h.clone(), id.to_string()));
            let _ = writeln!(io.out, "candidate\t{h}\t{id}");
        }
    }
    let _ = writeln!(io.out, "left\t{left}");
    Ok(0)
}

pub fn stash_claim(s: &S, a: &[String]) -> R {
    let (h, cid) = (arg(a, 0), arg(a, 1));
    if h.is_empty() || cid.is_empty() {
        return Err(die("usage: stash-claim <hash> <id|->"));
    }
    if !triaged(s, h).is_empty() {
        return Err(die(format!("already triaged: {h}")));
    }
    if !s.gt(&["stash", "list", "--format=%H"]).contains(h) {
        return Err(die(format!("no such stash: {h}")));
    }
    if cid == "-" {
        s.journal("stash-triage", "", h);
    } else {
        mkdir(s, "stash-claims");
        write(s, &format!("stash-claims/{cid}"), &format!("{h}\n"));
        s.journal("stash-triage", cid, h);
    }
    Ok(0)
}

pub fn unlanded(s: &S, io: &mut Io) -> R {
    let base = s.resolve_base();
    if base.is_empty() {
        return Ok(1);
    }
    let mut rows: Vec<String> = Vec::new();
    for l in read_lines(&s.completed) {
        let b = get(&l, "branch");
        if b.starts_with("radin/")
            && s.branch_exists(&b)
            && s.gt(&["cherry", &base, &b])
                .lines()
                .any(|c| c.starts_with('+'))
        {
            rows.push(format!(
                "{}\t{}\t{b}\torphan",
                get(&l, "id"),
                get(&l, "commit")
            ));
        }
    }
    for r in &rows {
        let _ = writeln!(io.out, "{r}");
    }
    Ok(i32::from(rows.is_empty()))
}

pub fn completed_list(s: &S, a: &[String], io: &mut Io) -> R {
    let long = arg(a, 0) == "--long";
    let lines = read_lines(&s.completed);
    if arg(a, 0) == "--json" {
        io.out.extend(lines.iter().map(|l| format!("{l}\n")));
        return Ok(i32::from(lines.is_empty()));
    }
    for l in &lines {
        let _ = write!(io.out, "{}\t{}", get(l, "id"), get(l, "commit"));
        if long {
            let _ = write!(io.out, "\t{}\t{}", get(l, "ts"), get(l, "title"));
        }
        let _ = writeln!(io.out);
    }
    Ok(i32::from(lines.is_empty()))
}

pub fn completed_show(s: &S, a: &[String], io: &mut Io) -> R {
    let id = arg(a, 0);
    if id.is_empty() {
        return Err(die("usage: completed-show <id>"));
    }
    let Some(l) = read_lines(&s.completed)
        .into_iter()
        .find(|l| get(l, "id") == id)
    else {
        return Ok(1);
    };
    for k in [
        "id",
        "commit",
        "title",
        "branch",
        "worktree",
        "plan",
        "ts",
        "created",
        "acceptance",
        "epic",
    ] {
        let _ = writeln!(io.out, "{k}\t{}", get(&l, k));
    }
    Ok(0)
}

fn trace_block(
    s: &S,
    id: &str,
    commit: &str,
    branch: &str,
    wt: &str,
    plan: &str,
    status: &str,
) -> String {
    let facts = s.state.join(format!("facts/{id}.md"));
    let facts = if facts.is_file() {
        facts.display().to_string()
    } else {
        String::new()
    };
    format!("task\t{id}\ncommit\t{commit}\nbranch\t{branch}\nworktree\t{wt}\nplan\t{plan}\nfacts\t{facts}\nstatus\t{status}\n")
}

pub fn trace(s: &S, a: &[String], io: &mut Io) -> R {
    let arg0 = arg(a, 0);
    if arg0.is_empty() {
        return Err(die("usage: trace <id|commit|branch>"));
    }
    let completed = read_lines(&s.completed);
    let done_block = |l: &str, c: &str, b: &str| {
        trace_block(
            s,
            &get(l, "id"),
            c,
            b,
            &get(l, "worktree"),
            &get(l, "plan"),
            "done",
        )
    };
    let mut id_read = String::new();
    if let Some(l) = completed.iter().find(|l| get(l, "id") == arg0) {
        id_read = done_block(l, &get(l, "commit"), &get(l, "branch"));
    } else if s.journal_lines().iter().any(|l| get(l, "id") == arg0) {
        let status = last_event(s, arg0, &["pending", "in_progress", "failed", "blocked"])
            .unwrap_or_default();
        id_read = trace_block(
            s,
            arg0,
            "",
            &s.task_branch(arg0),
            &s.task_worktree(arg0),
            &s.task_plans(arg0),
            &status,
        );
    }
    let mut commit_read = String::new();
    if arg0.chars().count() >= 7 {
        for l in &completed {
            let c = get(l, "commit");
            if c.chars().count() >= 7 && (c.starts_with(arg0) || arg0.starts_with(&c)) {
                commit_read += &done_block(l, &c, &get(l, "branch"));
            }
        }
    }
    let mut branch_read = String::new();
    for l in completed.iter().filter(|l| get(l, "branch") == arg0) {
        branch_read += &done_block(l, &get(l, "commit"), arg0);
    }
    let reads = [id_read, commit_read, branch_read];
    let found: Vec<&String> = reads.iter().filter(|r| !r.is_empty()).collect();
    match found.len() {
        1 => {
            io.out.push_str(found[0]);
            Ok(0)
        }
        0 => Err(die(format!(
            "\"{arg0}\" is not a traced task, commit or branch in {}",
            s.ns.display()
        ))),
        n => {
            let _ = writeln!(
                io.err,
                "radin-state: \"{arg0}\" is ambiguous, {n} candidate readings:"
            );
            for r in found {
                let _ = writeln!(io.err, "{r}---");
            }
            Ok(2)
        }
    }
}
