use super::done::{record_done, task_done};
use super::git::{dirty_files, gt, ok, wip_commit};
use super::plan_cover::{verify_edits, weakened};
use super::store::{get, num, MAX_ATTEMPTS};
use super::{arg, die, S};
use crate::backlog::{Fail, Io, R};
use std::fmt::Write;
use std::path::Path;

pub(super) fn order_title(s: &S, id: &str) -> (u64, String) {
    let order = s.entry(id).map_or(0, |e| num(&e, "order"));
    let title = s.task_title(id);
    (
        order,
        if title.is_empty() {
            id.to_string()
        } else {
            title
        },
    )
}

/// The FAILED route: None the first time (the router sends the debug prompt), the report line after that.
fn task_fail(s: &S, id: &str, reason: &str) -> Result<Option<String>, Fail> {
    let entry = s.need_entry(id)?;
    let (order, title) = order_title(s, id);
    if num(&entry, "debugged") == 0 {
        s.write_entry(
            id,
            &get(&entry, "status"),
            num(&entry, "attempts"),
            &get(&entry, "note"),
            Some(1),
        )?;
        s.dispatch_new(id, "debug");
        s.journal_ctx("debug", id, reason, &s.dispatch_extras(id, Some("debug")));
        return Ok(None);
    }
    let lines = s.journal_lines();
    let diagnosed = lines
        .iter()
        .any(|l| get(l, "event") == "diagnosis" && get(l, "id") == id);
    if !diagnosed
        && !s.exists(&format!("prompts/{id}-debug.md"))
        && lines
            .iter()
            .rfind(|l| get(l, "event") == "debug" && get(l, "id") == id)
            .is_some_and(|l| get(l, "detail") != reason)
    {
        return Err(die(format!(
            "{id} already reported a failure and awaits its debug pass; re-run with the line from the first report"
        )));
    }
    let note = if diagnosed {
        format!("{reason} (a diagnosis was recorded on the task file under **Root cause:**)")
    } else {
        reason.to_string()
    };
    s.write_entry(id, "failed", num(&entry, "attempts"), &note, None)?;
    s.entry_note(id, &format!("failed after its debug pass: {note}"));
    let parked = super::park::park(s, id, reason)?.unwrap_or_default();
    Ok(Some(format!(
        "❌ Task {order} '{title}' failed: {reason}. Kept on the backlog with a note, moving on.\n{parked}"
    )))
}

/// Commits a dirty tree of task `id` as a wip commit and sends the task back to pending; None when the tree is clean.
fn dirty_recover(s: &S, id: &str, word: &str) -> Result<Option<String>, Fail> {
    let dir = s.task_dir(id);
    if dirty_files(&dir).is_empty() {
        return Ok(None);
    }
    let (order, title) = order_title(s, id);
    let hash = wip_commit(
        &dir,
        id,
        &format!("Left uncommitted by the sub-agent (reported {word}). The task is not complete."),
    );
    let d = dir.display();
    let attempts = s.entry(id).map_or(0, |e| num(&e, "attempts"));
    s.write_entry(
        id,
        "pending",
        attempts,
        &format!("retrying: sub-agent left work uncommitted, saved as wip commit {hash} in {d}"),
        None,
    )?;
    s.entry_note(id, &format!("an earlier attempt left unfinished work, saved as wip commit {hash}. Build on it, verify it, and commit the rest."));
    s.journal(
        "wip",
        id,
        &format!("{hash} in {d} -- task {order} '{title}' left uncommitted"),
    );
    Ok(Some(format!("⚠️ Task {order} '{title}': sub-agent reported {word} but left a dirty tree. Committed as wip {hash}, back to pending for a retry.\n")))
}

/// Claude Code ends every leaf at once with "You've hit your 5-hour limit · resets 1:10am".
fn usage_limit(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("hit your") && t.contains("limit")
}

fn infra_error(text: &str) -> bool {
    let t = text.to_lowercase();
    let literals = [
        "api error",
        "overloaded",
        "429",
        "529",
        "timed out",
        "timeout",
        "econnreset",
        "socket hang up",
        "network error",
        "connection reset",
        "connection refused",
        "connection error",
        "connection closed",
        "ratelimit",
    ];
    literals.iter().any(|l| t.contains(l))
        || t.match_indices("rate").any(|(i, _)| {
            let r = &t[i + 4..];
            r.starts_with("limit")
                || r.chars()
                    .next()
                    .is_some_and(|c| r[c.len_utf8()..].starts_with("limit"))
        })
}

pub(super) fn first_hash(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let n = b[i..]
            .iter()
            .take_while(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
            .count();
        if n >= 7 {
            return Some(text[i..i + n.min(40)].to_string());
        }
        i += n.max(1);
    }
    None
}

/// Paths of a `no commit, gitignored: <path>[, <path>]` first clause: work on ignored files has no commit to name.
fn ignored_paths(detail: &str) -> Option<Vec<String>> {
    let rest = detail.strip_prefix("no commit, gitignored:")?;
    let list = rest.split_once(';').map_or(rest, |x| x.0);
    Some(list.split(',').map(|p| p.trim().to_string()).collect())
}

/// Why `paths` fail as ignored work in the main checkout, or `None` when each exists and git ignores it.
fn ignored_gap(s: &S, paths: &[String]) -> Option<String> {
    for p in paths {
        let rel = Path::new(p).strip_prefix(&s.root).unwrap_or(Path::new(p));
        if p.is_empty() || rel.starts_with(".radin") {
            return Some(format!("'{p}' is not a path radin lets a task own"));
        }
        if !s.root.join(p).exists() {
            return Some(format!("{p} does not exist in {}", s.root.display()));
        }
        if !ok(&s.root, &["check-ignore", "-q", "--", p]) {
            return Some(format!("git does not ignore {p}"));
        }
    }
    None
}

const EXEC_CHECKS: [(&str, bool); 2] = [("test", true), ("lint", true)];
const PLAN_CHECKS: [(&str, bool); 1] = [("plan-review", false)];

fn parsed_checks(line: &str) -> Vec<(&str, &str)> {
    let clause = line.rsplit_once("; checks:").map_or("", |x| x.1);
    clause
        .split(',')
        .filter_map(|i| i.split_once('='))
        .map(|(k, v)| (k.trim(), v.split_whitespace().next().unwrap_or("")))
        .collect()
}

/// Required keys that the last `; checks:` clause of `line` reports as `fail`.
fn failed_checks(line: &str, required: &[(&'static str, bool)]) -> Vec<&'static str> {
    let got = parsed_checks(line);
    required
        .iter()
        .filter(|(k, _)| got.iter().any(|(gk, gv)| gk == k && *gv == "fail"))
        .map(|(k, _)| *k)
        .collect()
}

/// Required keys the last `; checks:` clause of `line` lacks; the bool allows `na`.
fn missing_checks(line: &str, required: &[(&'static str, bool)]) -> Vec<&'static str> {
    let got = parsed_checks(line);
    required
        .iter()
        .filter(|(k, na)| {
            !got.iter()
                .any(|(gk, gv)| gk == k && (*gv == "pass" || (*na && *gv == "na")))
        })
        .map(|(k, _)| *k)
        .collect()
}

fn usage_ok(u: &str) -> bool {
    let f: Vec<&str> = u.split(' ').collect();
    f.len() == 4
        && matches!(f[0], "planning" | "execution" | "debug" | "factfind")
        && f[1..]
            .iter()
            .all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        && f[1..].iter().any(|n| n.bytes().any(|c| c != b'0'))
}

pub fn task_report(s: &S, a: &[String], io: &mut Io) -> R {
    let (mut fuse, mut usages, mut rest) = (false, Vec::new(), Vec::new());
    let mut it = a.iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--next" => fuse = true,
            "--usage" => usages.push(
                it.next()
                    .ok_or_else(|| die("--usage needs a value"))?
                    .clone(),
            ),
            _ => rest.push(x.clone()),
        }
    }
    if fuse && s.lane_mode() == "lanes" {
        return Err(die(
            "--next is refused in lane mode (lane-mode is lanes): drop --next, a lane never claims a task outside its epic",
        ));
    }
    if !fuse {
        return report_inner(s, &rest, &usages, io);
    }
    let mut child = Io::default();
    let r = report_inner(s, &rest, &usages, &mut child);
    io.out.push_str(&child.out);
    io.err.push_str(&child.err);
    let rc = r?;
    if rc != 0 || child.out.lines().last() != Some("next\tcontinue") {
        return Ok(rc);
    }
    super::done::task_next(s, "", None, io)
}

fn next_continue(io: &mut Io) -> R {
    io.out.push_str("next\tcontinue\n");
    Ok(0)
}

/// The commits to judge for a task: all of them in a lane that recorded where the task began, else the reported one with an empty start. A merge in the range brings in other work, so it falls back too.
fn task_range(s: &S, id: &str, hash: &str) -> (String, String) {
    let dir = s.task_dir(id);
    let from = s.read(&format!("lane-base/{id}")).trim().to_string();
    let linear = !hash.is_empty()
        && !from.is_empty()
        && ok(&dir, &["merge-base", "--is-ancestor", &from, hash])
        && ok(&dir, &["merge-base", "--is-ancestor", hash, "HEAD"])
        && gt(
            &dir,
            &["rev-list", "--merges", "--count", &format!("{from}..HEAD")],
        ) == "0";
    if linear {
        (from, "HEAD".into())
    } else {
        (String::new(), hash.to_string())
    }
}

/// Why `task-report` could not accept this SUCCESS line, told while the leaf still has its context to fix it.
fn success_gap(s: &S, id: &str, line: &str) -> Option<String> {
    let lacks: Vec<_> = missing_checks(line, &EXEC_CHECKS)
        .into_iter()
        .filter(|k| !failed_checks(line, &EXEC_CHECKS).contains(k))
        .collect();
    if !lacks.is_empty() {
        return Some(format!(
            "the checks: clause lacks {} (pass|na)",
            lacks.join(", ")
        ));
    }
    let detail = line.split_once('—').map_or(line, |x| x.1).trim_start();
    if let Some(paths) = ignored_paths(detail) {
        return ignored_gap(s, &paths);
    }
    let Some(hash) = first_hash(detail) else {
        return Some("no commit hash in the line".into());
    };
    let commit = format!("{hash}^{{commit}}");
    let dir = s.task_dir(id);
    (!ok(&dir, &["rev-parse", "--verify", "--quiet", &commit]))
        .then(|| format!("{hash} is not a commit in {}", dir.display()))
}

/// Saves a leaf's `STATUS:` line from stdin, so the router's `task-report <id>` never retypes it.
pub fn task_status(s: &S, a: &[String]) -> R {
    let id = arg(a, 0);
    let line = s.c.stdin.trim();
    if id.is_empty() || id.contains('/') || !line.contains("STATUS:") {
        return Err(die("usage: task-status <id> (stdin: the STATUS: line)"));
    }
    s.need_entry(id)?;
    let head = line.split_once("STATUS:").map_or("", |x| x.1).trim_start();
    let words = [
        "SUCCESS",
        "FAILED",
        "INCONCLUSIVE",
        "BLOCKED",
        "PLANNED",
        "SPLIT",
    ];
    let gap = if head.starts_with("SUCCESS") {
        success_gap(s, id, line)
    } else if head.starts_with("SPLIT") {
        super::split::gap(s, id, line)
    } else if words.iter().any(|w| head.starts_with(w)) {
        None
    } else {
        Some(format!("no {} after STATUS:", words.join("/")))
    };
    if let Some(why) = gap {
        return Err(die(format!(
            "line not saved: {why}. Fix it and save it again"
        )));
    }
    super::mkdir(s, "status");
    super::write(s, &format!("status/{id}.txt"), line);
    Ok(0)
}

fn report_inner(s: &S, a: &[String], usages: &[String], io: &mut Io) -> R {
    let id = arg(a, 0);
    if id.is_empty() {
        return Err(die(
            "usage: task-report <id> [<STATUS line>]  |  task-report <id> --no-status <last line>",
        ));
    }
    let saved;
    let third = match arg(a, 1) {
        "" => {
            saved = s.read(&format!("status/{id}.txt"));
            if saved.is_empty() {
                return Err(die(format!(
                    "{id} saved no STATUS line: pass the sub-agent's last line, or --no-status"
                )));
            }
            saved.as_str()
        }
        t => t,
    };
    if s.entry(id).is_none() && super::finished(&s.state, id) {
        return late_report(s, id, third, io);
    }
    let entry = s.need_entry(id)?;
    for u in usages {
        if usage_ok(u) {
            let kind = u.split(' ').next();
            s.journal_ctx("usage", id, u, &s.dispatch_extras(id, kind));
        } else {
            let _ = writeln!(io.err, "radin-state: ignoring malformed --usage: {u}");
        }
    }
    let attempts = num(&entry, "attempts");
    let note = get(&entry, "note");
    if third == "--no-status" {
        let last = arg(a, 2);
        let (order, title) = order_title(s, id);
        if note.starts_with("planning dispatch") {
            s.write_entry(id, "pending", attempts, &note, None)?;
            let _ = writeln!(io.out, "⚠️ Task {order} '{title}': planning sub-agent returned no STATUS line (attempt {attempts} of {MAX_ATTEMPTS}). Back to pending for a retry.");
            return next_continue(io);
        }
        if usage_limit(last) {
            let spent = attempts.saturating_sub(1);
            let why = format!("usage limit, retrying: {last}");
            s.write_entry(id, "pending", spent, &why, None)?;
            let _ = writeln!(io.out, "⚠️ Task {order} '{title}': sub-agent hit a usage limit ({last}). Back to pending, no attempt counted. Dispatch nothing until it resets.");
            return next_continue(io);
        }
        if infra_error(last) {
            s.write_entry(
                id,
                "pending",
                attempts,
                &format!("infra error, retrying: {last}"),
                None,
            )?;
            let _ = writeln!(io.out, "⚠️ Task {order} '{title}': sub-agent died on an infra error ({last}). Back to pending for a retry (attempt {attempts} of {MAX_ATTEMPTS} so far).");
            return next_continue(io);
        }
        if let Some(m) = dirty_recover(s, id, "no STATUS line")? {
            io.out.push_str(&m);
            return next_continue(io);
        }
        s.write_entry(
            id,
            "pending",
            attempts,
            &format!("retrying: sub-agent returned no STATUS line; last words: {last}"),
            None,
        )?;
        let _ = writeln!(io.out, "⚠️ Task {order} '{title}': sub-agent returned no STATUS line (attempt {attempts} of {MAX_ATTEMPTS}). Back to pending for a retry.");
        return next_continue(io);
    }
    let line = third;
    // A summary may quote another status word, so only the word after `STATUS:` counts.
    let head = line
        .split_once("STATUS:")
        .map_or(line, |x| x.1)
        .trim_start();
    let (mut word, mut tag) = ("", "");
    if head.starts_with("PLANNED") {
        word = "PLANNED";
    } else if head.starts_with("SPLIT") {
        word = "SPLIT";
    } else if head.starts_with("BLOCKED (FACT)") {
        (word, tag) = ("BLOCKED", "FACT");
    } else if head.starts_with("BLOCKED (DECISION)") {
        (word, tag) = ("BLOCKED", "DECISION");
    } else if head.starts_with("BLOCKED (PREREQUISITE)") {
        (word, tag) = ("BLOCKED", "PREREQUISITE");
    } else if head.starts_with("INCONCLUSIVE") {
        word = "INCONCLUSIVE";
    } else if head.starts_with("SUCCESS") {
        word = "SUCCESS";
    } else if head.starts_with("FAILED") {
        word = "FAILED";
    }
    if word.is_empty() {
        return Err(die(format!("no SUCCESS/FAILED/INCONCLUSIVE/BLOCKED in that line: {line} -- pass --no-status when the sub-agent produced none")));
    }
    let required: &[(&'static str, bool)] = match word {
        "SUCCESS" => &EXEC_CHECKS,
        "PLANNED"
            if !matches!(
                line.split_once('—').map_or(line, |x| x.1),
                d if d.starts_with(" none needed") || d.starts_with(" deferred")
            ) =>
        {
            &PLAN_CHECKS
        }
        _ => &[],
    };
    let lacks = missing_checks(line, required);
    let failed = failed_checks(line, required);
    let mut forced = None;
    if !failed.is_empty() {
        forced = Some(format!(
            "reported {word} with a failing check: {}",
            failed.join(", ")
        ));
        word = "INCONCLUSIVE";
    } else if !lacks.is_empty() {
        // An absent check word never discards finished work: warn and keep the word.
        let msg = format!(
            "reported {word} without a passing check: {}",
            lacks.join(", ")
        );
        s.journal("warn", id, &msg);
        let _ = writeln!(io.err, "radin-state: warning: {id}: {msg}");
    }
    if word == "PLANNED" {
        let detail = line.split_once('—').map_or(line, |x| x.1);
        if detail.starts_with(" deferred") {
            let _ = writeln!(io.out, "task-report: deferred {id}");
            return next_continue(io);
        }
        if detail.starts_with(" none needed") {
            s.bl_must(&["set-meta", id, "planning", "--none"], "")?;
        }
        let size = if detail.contains("complexity low:") {
            "low"
        } else if detail.contains("complexity medium:") {
            "medium"
        } else if detail.contains("complexity high:") {
            "high"
        } else {
            ""
        };
        if size.is_empty() {
            let _ = writeln!(
                io.err,
                "radin-state: PLANNED line for {id} has no \"complexity low|medium|high:\"; left unsized"
            );
        } else {
            s.bl_must(&["set-meta", id, "complexity", size], "")?;
        }
        if detail.contains("; exclusive:") {
            s.bl_must(&["set-meta", id, "exclusive", "yes"], "")?;
        }
        s.journal(
            "planned",
            id,
            &format!(
                "complexity={} exclusive={} plan={}",
                if size.is_empty() { "unsized" } else { size },
                if detail.contains("; exclusive:") {
                    "yes"
                } else {
                    "no"
                },
                if detail.starts_with(" none needed") {
                    "none"
                } else {
                    "yes"
                }
            ),
        );
        // An execution leaf that stops at its plan holds the claim; release it so the next pick runs the plan.
        if let Some(e) = s.entry(id).filter(|e| get(e, "status") == "in_progress") {
            s.write_entry(id, "pending", num(&e, "attempts"), "", None)?;
        }
        let _ = writeln!(io.out, "task-report: planned {id}");
        return next_continue(io);
    }
    if let Some(m) = dirty_recover(s, id, word)? {
        io.out.push_str(&m);
        return next_continue(io);
    }
    if word == "SPLIT" {
        // The leaf's final message is one line; the slices are in the text it saved.
        let saved = s.read(&format!("status/{id}.txt"));
        let text = if line.contains("slice:") {
            line
        } else {
            &saved
        };
        let ids = super::split::apply(s, id, text)?;
        let (order, title) = order_title(s, id);
        let _ = writeln!(
            io.out,
            "🔀 Task {order} '{title}' is too big for one agent. {} slices run first: {}. It closes after them.",
            ids.len(),
            ids.join(", ")
        );
        return next_continue(io);
    }
    let detail = if let Some((_, d)) = line.split_once('—') {
        d
    } else if let Some((_, d)) = line.split_once(" -- ") {
        d
    } else {
        line
    };
    let mut detail =
        forced.unwrap_or_else(|| detail.strip_prefix(' ').unwrap_or(detail).to_string());
    if word == "BLOCKED" && tag == "PREREQUISITE" {
        let (cat, title, needs, decision) = super::prereq::parse_line(&detail);
        match super::prereq::file(s, id, &cat, &title, &needs, &decision) {
            Ok(new) => {
                let (order, dep_title) = order_title(s, id);
                let why = if decision.is_empty() {
                    String::new()
                } else {
                    format!(", which is blocked: {decision}")
                };
                let _ = writeln!(
                    io.out,
                    "⏸️ Task {order} '{dep_title}' waits on prerequisite {new} '{title}'{why}."
                );
                return next_continue(io);
            }
            Err(e) => {
                detail = e.msg.trim().to_string();
                tag = "FACT";
            }
        }
    }
    if word == "BLOCKED" {
        if tag == "FACT" {
            s.dispatch_new(id, "factfind");
        }
        s.write_entry_as(id, "blocked", &tag.to_lowercase(), attempts, &detail, None)?;
        let _ = writeln!(io.out, "next\tclarify {tag}");
        return Ok(0);
    }
    if word == "INCONCLUSIVE" {
        let parked = super::park::park(s, id, &format!("inconclusive: {detail}"))?;
        // `dep-owed` reads the work's hash from this note.
        let at = parked
            .as_deref()
            .and_then(|l| l.trim_end().rsplit('\t').next())
            .map_or(String::new(), |tip| format!(" (work at {tip})"));
        s.write_entry_as(
            id,
            "blocked",
            "inconclusive",
            attempts,
            &format!("inconclusive{at}: {detail}"),
            None,
        )?;
        let (order, title) = order_title(s, id);
        s.entry_note(id, &format!("inconclusive: {detail}"));
        let _ = writeln!(io.out, "⚠️ Task {order} '{title}' inconclusive: {detail}. Not counted as a pass. Kept on the backlog with a note, moving on.");
        io.out.push_str(&parked.unwrap_or_default());
        return next_continue(io);
    }
    if word == "SUCCESS" {
        let hash = match ignored_paths(&detail) {
            Some(paths) => match ignored_gap(s, &paths) {
                Some(why) => {
                    detail = format!("reported SUCCESS with no commit, but {why}");
                    None
                }
                None => Some(String::new()),
            },
            None => {
                let h = first_hash(&detail);
                if h.is_none() {
                    detail = "reported SUCCESS with no commit hash in the line".into();
                }
                h
            }
        };
        if let Some(hash) = hash {
            let (order, title) = order_title(s, id);
            let unproven = unproven_criteria(s, id);
            let plan = s.plan_files(id);
            let (from, tip) = task_range(s, id, &hash);
            let edits = verify_edits(&s.task_dir(id), &from, &tip, &plan);
            if !edits.is_empty() {
                s.journal("verify-edit", id, &edits);
                s.telemetry(
                    "verify-edit",
                    &[
                        format!("task={id}"),
                        format!("commit={hash}"),
                        format!("files={edits}"),
                    ],
                );
            }
            let weak = weakened(&s.task_dir(id), &from, &tip);
            if !weak.is_empty() {
                s.journal("weakened", id, &weak);
                s.telemetry(
                    "weakened",
                    &[
                        format!("task={id}"),
                        format!("commit={hash}"),
                        format!("what={weak}"),
                    ],
                );
            }
            if !hash.is_empty() {
                match stamp_of(&s.task_dir(id), &hash).as_deref() {
                    None => s.journal("unstamped", id, &hash),
                    Some(t) if t.contains("risk=high") => s.journal("risk", id, "high"),
                    Some(_) => {}
                }
            }
            let mut d = Io::default();
            let r = if hash.is_empty() {
                record_done(s, id, "", &mut d)
            } else {
                task_done(s, id, &hash, &mut d)
            };
            let done_out = format!(
                "{}{}",
                d.out,
                d.err + &r.as_ref().err().map_or(String::new(), |e| e.msg.clone())
            );
            if matches!(r, Ok(0)) {
                io.out.push_str(&done_out);
                let body = detail
                    .rsplit_once("; checks:")
                    .map_or(detail.as_str(), |x| x.0);
                if let Some((_, sum)) = body.split_once(';') {
                    let sum = sum.trim_start_matches(' ');
                    if !sum.is_empty() {
                        s.journal("summary", id, sum);
                    }
                }
                let _ = writeln!(io.out, "{}", done_line(order, &title, &hash, body));
                for c in &unproven {
                    s.journal("unproven", id, c);
                }
                return next_continue(io);
            }
            detail = format!(
                "reported SUCCESS at {hash}, which does not validate: {}",
                done_out.trim_end_matches('\n')
            );
        }
    }
    match task_fail(s, id, &detail)? {
        Some(m) => {
            io.out.push_str(&m);
            next_continue(io)
        }
        None => {
            let (order, title) = order_title(s, id);
            let _ = writeln!(
                io.out,
                "⚠️ Task {order} '{title}' failed: {detail}. Its one debug pass is next."
            );
            io.out.push_str("next\tdebug\n");
            Ok(0)
        }
    }
}

/// A leaf that reports again after its task landed. Its new commits are on the lane and merge with it.
fn late_report(s: &S, id: &str, line: &str, io: &mut Io) -> R {
    super::late_fact(
        &s.state,
        id,
        &format!("**Fact:** [inferred] reported after the task was done: {line}"),
    );
    s.journal("late-report", id, line);
    let _ = writeln!(
        io.out,
        "📝 Task '{id}' was done already. Its late report is in its facts file."
    );
    if !line.contains("STATUS: SUCCESS") {
        let _ = writeln!(
            io.out,
            "  The task stays done. File what is wrong: radin backlog add fix \"<title>\" --origin {id}"
        );
    }
    next_continue(io)
}

/// The user's whole message about a SUCCESS, so the router writes none of its own.
fn done_line(order: u64, title: &str, hash: &str, body: &str) -> String {
    let clause = |key: &str| {
        let rest = body.split_once(key)?.1;
        let end = ["; chose:", "; open:"]
            .iter()
            .filter_map(|k| rest.find(k))
            .min()
            .unwrap_or(rest.len());
        Some(rest[..end].trim().to_string()).filter(|c| !c.is_empty() && c != "none")
    };
    let at = if hash.is_empty() {
        String::new()
    } else {
        format!(" ({hash})")
    };
    let mut line = format!("✅ Task {order} '{title}' done{at}");
    if let Some(b) = clause("built:") {
        line += &format!(": {b}");
    }
    if let Some(o) = clause("open:") {
        line += &format!("\n  Open: {o}");
    }
    line
}

/// The `Verified:` trailer of commit `hash`, or None when the commit has none.
fn stamp_of(dir: &Path, hash: &str) -> Option<String> {
    let t = super::git::g(
        dir,
        &[
            "log",
            "-1",
            "--format=%(trailers:key=Verified,valueonly)",
            hash,
        ],
    )?;
    let t = t.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// True for a criterion made only of `make format|lint|test|check` passing, which the session gate already runs.
fn gate_criterion(c: &str) -> bool {
    let c = c.to_lowercase().replace(',', " ");
    let mut w = c.split_whitespace().peekable();
    w.peek().is_some()
        && c.contains("make ")
        && w.all(|x| {
            [
                "make", "format", "lint", "test", "check", "and", "pass", "passes", "clean",
            ]
            .contains(&x)
        })
}

/// Acceptance criteria no `**Fact:** [measured]` line starts with; read before task-done deletes the task file.
fn unproven_criteria(s: &S, id: &str) -> Vec<String> {
    let facts: Vec<String> = s
        .field(id, "TASK_FILE")
        .ok()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| {
            t.lines()
                .filter(|l| l.contains("**Fact:** [measured] "))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let meta = s.bl_ok(&["meta", id]).unwrap_or_default();
    meta.lines()
        .filter_map(|l| l.strip_prefix("acceptance\t"))
        .filter(|c| {
            !gate_criterion(c)
                && !super::branches::handed_over(s, id, c)
                && !facts
                    .iter()
                    .any(|f| f.starts_with(&format!("**Fact:** [measured] {c}")))
        })
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_criterion_matches_only_make_target_passes() {
        assert!(gate_criterion("make format, make lint and make test pass"));
        assert!(gate_criterion("make check passes"));
        assert!(!gate_criterion("make check passes and the TUI shows X"));
        assert!(!gate_criterion("lint output is clean"));
    }

    #[test]
    fn missing_checks_applies_the_value_matrix() {
        let ok = "x; checks: test=pass, lint=na";
        assert!(missing_checks(ok, &EXEC_CHECKS).is_empty());
        assert_eq!(missing_checks("x", &EXEC_CHECKS), ["test", "lint"]);
        let na = "x; checks: test=na, lint=na";
        assert!(missing_checks(na, &EXEC_CHECKS).is_empty());
        let fail = "x; checks: test=fail, lint=pass, review=pass";
        assert_eq!(missing_checks(fail, &EXEC_CHECKS), ["test"]);
        let extra = "x; checks: test=pass, lint=pass, review=pass, other=skipped";
        assert!(missing_checks(extra, &EXEC_CHECKS).is_empty());
        let quoted = "a; checks: test=pass; built: y; checks: test=pass, lint=pass, review=pass";
        assert!(missing_checks(quoted, &EXEC_CHECKS).is_empty());
        assert_eq!(
            missing_checks("x; checks: plan-review=na", &PLAN_CHECKS),
            ["plan-review"]
        );
        assert!(missing_checks("x; checks: plan-review=pass", &PLAN_CHECKS).is_empty());
        let noted = "x; checks: plan-review=pass (self-reviewed; no device run, ok)";
        assert!(missing_checks(noted, &PLAN_CHECKS).is_empty());
        let noted_fail = "x; checks: plan-review=fail (was pass before)";
        assert_eq!(missing_checks(noted_fail, &PLAN_CHECKS), ["plan-review"]);
        assert_eq!(failed_checks(noted_fail, &PLAN_CHECKS), ["plan-review"]);
        assert_eq!(failed_checks(fail, &EXEC_CHECKS), ["test"]);
        assert!(failed_checks(na, &EXEC_CHECKS).is_empty());
        assert!(failed_checks("x", &EXEC_CHECKS).is_empty());
    }
}
