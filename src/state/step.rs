//! `step`: one pass of the Phase 4 lane loop, safe to call while agents run. It runs every
//! deterministic verb itself and prints only the work a sub-agent or the router must start.
use super::store::{get, read_lines};
use super::{arg, die, mkdir, write, S};
use crate::backlog::{Io, R};
use std::collections::BTreeSet;
use std::fmt::Write as _;

// One file per agent that is out, so a second `step` never starts it twice.
/// Task id -> its lane, which queues for merge after the report.
const TASK: &str = "step/task";
/// Lanes; `lane-gate --report` clears one.
pub(super) const GATE: &str = "step/gate";
/// Lanes; `sync-done` or `lane-merge --abort` clears one.
pub(super) const MERGE_SYNC: &str = "step/merge-sync";
/// Claimed tasks that wait on their sync agent; `sync-done` moves one to `SYNCED`.
pub(super) const SYNC: &str = "step/sync";
const SYNCED: &str = "step/synced";
/// Claimed tasks that run alone later.
const EXCLUSIVE: &str = "step/exclusive";

#[derive(Default)]
struct Round {
    /// Lines the router prints verbatim, each once.
    info: Vec<String>,
    /// Dispatch lines the router runs in one message.
    run: Vec<String>,
    /// `(lane, line)` of exclusive tasks claimed this round.
    alone: Vec<(String, String)>,
    /// Lanes that have a task out, so `task-next --lane` skips them.
    busy: BTreeSet<String>,
    /// `out<TAB>kind<TAB>target` per agent an earlier `step` handed out.
    out: Vec<String>,
    /// Most agents out at once.
    cap: usize,
    err: String,
}

impl Round {
    fn say(&mut self, l: &str) {
        if !l.is_empty() && !self.info.iter().any(|x| x == l) {
            self.info.push(l.to_string());
        }
    }

    fn full(&self) -> bool {
        self.out.len() + self.run.len() >= self.cap
    }
}

fn mark(s: &S, dir: &str, name: &str, text: &str) {
    mkdir(s, dir);
    write(s, &format!("{dir}/{name}"), &format!("{text}\n"));
}

/// True while the task's leaf, debug leaf or fact-finder runs.
fn task_out(s: &S, e: &str) -> bool {
    let id = get(e, "id");
    match get(e, "status").as_str() {
        "in_progress" => ![SYNC, SYNCED, EXCLUSIVE]
            .iter()
            .any(|d| s.exists(&format!("{d}/{id}"))),
        "blocked" => {
            get(e, "reason") == "fact"
                && s.exists(&format!("{TASK}/{id}"))
                && s.bl_ok(&["open-decisions", &id]).is_none()
        }
        _ => false,
    }
}

/// Lists the agents still out and returns the lanes whose task reported since the last call.
fn collect(s: &S, r: &mut Round) -> Result<BTreeSet<String>, crate::backlog::Fail> {
    for e in read_lines(&s.steps).iter().filter(|e| task_out(s, e)) {
        let id = get(e, "id");
        let lane = super::lanes::task_epic(s, &id)?;
        if !s.exists(&format!("{TASK}/{id}")) {
            mark(s, TASK, &id, &lane);
        }
        r.out.push(format!("out\ttask\t{id}"));
        r.busy.insert(lane);
    }
    for (dir, kind) in [(GATE, "gate"), (SYNC, "sync"), (MERGE_SYNC, "merge-sync")] {
        for (name, _) in s.files_in(dir) {
            r.out.push(format!("out\t{kind}\t{name}"));
        }
    }
    let mut reported = BTreeSet::new();
    for (id, _) in s.files_in(TASK) {
        if !r.out.contains(&format!("out\ttask\t{id}")) {
            let rel = format!("{TASK}/{id}");
            reported.insert(s.read(&rel).trim().to_string());
            s.rm(&rel);
        }
    }
    Ok(reported)
}

/// Forgets every agent of a dead session.
pub(super) fn forget(s: &S) {
    let _ = std::fs::remove_dir_all(s.state.join("step"));
}

/// The sync agent of a task or a queued lane reported SUCCESS.
pub fn sync_done(s: &S, a: &[String]) -> R {
    let (kind, target) = (arg(a, 0), arg(a, 1));
    let dir = match kind {
        "sync" => SYNC,
        "merge-sync" => MERGE_SYNC,
        _ => "",
    };
    if a.len() != 2 || dir.is_empty() || target.is_empty() || target.contains('/') {
        return Err(die("usage: sync-done <sync|merge-sync> <target>"));
    }
    let rel = format!("{dir}/{target}");
    if !s.exists(&rel) {
        return Err(die(format!("no {kind} agent is out for {target}")));
    }
    if kind == "sync" {
        mark(s, SYNCED, target, s.read(&rel).trim_end());
    }
    s.rm(&rel);
    Ok(0)
}

fn call(s: &S, r: &mut Round, args: &[&str]) -> (i32, String) {
    let a: Vec<String> = args.iter().map(|x| (*x).to_string()).collect();
    let mut io = Io::default();
    let code = super::dispatch(s.c, &a, &mut io).unwrap_or_else(|e| {
        io.err.push_str(&e.msg);
        e.code
    });
    r.err.push_str(&io.err);
    (code, io.out)
}

fn kv<'a>(out: &'a str, key: &str) -> &'a str {
    out.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('\t'))
        .unwrap_or("")
}

fn field(l: &str, i: usize) -> &str {
    l.lines()
        .next()
        .unwrap_or("")
        .split('\t')
        .nth(i)
        .unwrap_or("")
}

/// One dispatch line: `<kind> <target> <name> <model> <effort> <prompt>`, `-` for an unset field.
fn line(kind: &str, target: &str, out: &str) -> String {
    let or = |v: &str| {
        if v.is_empty() {
            "-".to_string()
        } else {
            v.to_string()
        }
    };
    format!(
        "{kind}\t{target}\t{}\t{}\t{}\t{}",
        kv(out, "name"),
        or(kv(out, "model")),
        or(kv(out, "effort")),
        kv(out, "prompt")
    )
}

fn prompt(s: &S, r: &mut Round, args: &[&str]) -> Option<String> {
    let mut v = vec!["prompt"];
    v.extend_from_slice(args);
    let (code, out, err) = (s.c.cli)(&s.root, &v, "");
    r.err.push_str(&err);
    (code == 0).then_some(out)
}

/// Read from the markers: `lanes-show` leaves out a lane whose last task is done but not merged.
fn running(s: &S) -> Vec<String> {
    s.files_in("lanes")
        .into_iter()
        .map(|(lane, _)| lane)
        .filter(|lane| s.read(&format!("lanes/{lane}")).trim() == "running")
        .collect()
}

/// Routes the gate of a merge group; true when its lanes are done and the queue can move.
fn gate(s: &S, r: &mut Round, lead: &str) -> bool {
    let out = call(s, r, &["lane-gate", lead]).1;
    match field(&out, 0) {
        v @ ("green" | "red") => {
            if v == "red" {
                r.say(out.trim_end());
            }
            for e in super::gate::group(s, lead) {
                call(s, r, &["lane-done", &e]);
            }
            true
        }
        "run" => {
            if let Some(p) = prompt(s, r, &["gate", "--lane", lead]) {
                mark(s, GATE, lead, "");
                r.run.push(line("gate", lead, &p));
            }
            false
        }
        _ => false,
    }
}

/// Queues `lanes`, merges every queued lane it can, then starts one gate for them all; true on any change.
fn merge(s: &S, r: &mut Round, lanes: &BTreeSet<String>) -> bool {
    let mut moved = false;
    for e in lanes {
        let (code, out) = call(s, r, &["lane-queue", e]);
        match field(&out, 0) {
            "" if code == 0 => {
                moved |= call(s, r, &["lane-done", e]).0 == 0;
            }
            "empty" => {
                call(s, r, &["lane-done", e]);
                moved = true;
            }
            "queued" => moved = true,
            _ => {}
        }
    }
    loop {
        // A gate reads the main checkout, so nothing merges while one runs.
        if r.full() || !s.files_in(GATE).is_empty() {
            return moved;
        }
        let next = super::mergeq::pick(s);
        // `lane-merge` prints `committed` lines before its verdict.
        let seen = r.err.len();
        let (code, all) = call(s, r, &["lane-merge"]);
        let mut out = String::new();
        for l in all.lines() {
            if l.starts_with("committed\t") {
                r.say(l);
            } else {
                out = l.to_string();
            }
        }
        let epic = field(&out, 1).to_string();
        match field(&out, 0) {
            "merged" => {
                if super::gate::state_of(s, &epic) == "green" {
                    gate(s, r, &epic);
                }
                moved = true;
                continue;
            }
            "conflict" => {
                if let Some(p) = prompt(s, r, &["sync", "--lane", &epic, field(&out, 2)]) {
                    mark(s, MERGE_SYNC, &epic, "");
                    r.run.push(line("merge-sync", &epic, &p));
                    continue;
                }
            }
            _ => {}
        }
        // The merged lanes go first: an error on the next lane must not keep them from their gate.
        if let Some(lead) = super::mergeq::lead(s) {
            if gate(s, r, &lead) {
                moved = true;
                continue;
            }
            return moved;
        }
        // An error with nothing left to wait for would strand every lane behind this one.
        let Some(e) = next.filter(|_| code == 1 && r.out.is_empty() && r.run.is_empty()) else {
            return moved;
        };
        let why = r.err[seen..].lines().last().unwrap_or("").to_string();
        super::mergeq::set(s, &e, "held");
        s.journal("lane-held", "", &format!("{e}: {why}"));
        r.say(&format!("held\t{e}\t{why}"));
        moved = true;
    }
}

fn exclusive(s: &S, id: &str) -> bool {
    s.bl_ok(&["meta", id])
        .is_some_and(|m| m.lines().any(|l| l == "exclusive\tyes"))
}

/// Syncs a claimed task's lane, then hands the task out or holds it for a sync agent.
fn hand_out(s: &S, r: &mut Round, lane: &str, id: &str, task: &str) {
    let (code, out) = call(s, r, &["lane-sync", id]);
    if code == 3 {
        if let Some(p) = prompt(s, r, &["sync", id]) {
            r.run.push(line("sync", id, &p));
            mark(s, SYNC, id, &format!("{lane}\n{task}"));
        }
    } else if code != 0 {
        r.say(out.trim_end());
    } else if exclusive(s, id) {
        r.alone.push((lane.to_string(), task.to_string()));
    } else {
        r.run.push(task.to_string());
        mark(s, TASK, id, lane);
    }
}

fn held(s: &S, r: &mut Round) {
    for dir in [SYNC, SYNCED, EXCLUSIVE] {
        for (id, _) in s.files_in(dir) {
            let rel = format!("{dir}/{id}");
            let text = s.read(&rel);
            let (lane, task) = text.trim_end().split_once('\n').unwrap_or_default();
            if s.entry(&id)
                .is_none_or(|e| super::store::get(&e, "status") != "in_progress")
            {
                s.rm(&rel);
                continue;
            }
            r.busy.insert(lane.to_string());
            if dir == EXCLUSIVE {
                r.alone.push((lane.to_string(), task.to_string()));
                s.rm(&rel);
            } else if dir == SYNCED && !r.full() {
                s.rm(&rel);
                hand_out(s, r, lane, &id, task);
            }
        }
    }
}

/// The 1-minute load average, or None where the system gives none.
fn load() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/loadavg").ok().or_else(|| {
        let o = std::process::Command::new("sysctl")
            .args(["-n", "vm.loadavg"])
            .output()
            .ok()?;
        String::from_utf8(o.stdout).ok()
    })?;
    text.split_whitespace().find_map(|w| w.parse().ok())
}

/// Why this machine takes no more agents: its load is above `RADIN_MAX_LOAD` (a number or `off`), by
/// default twice its cores.
fn overload(s: &S) -> Option<String> {
    let set = (s.c.env)("RADIN_MAX_LOAD").unwrap_or_default();
    if set == "off" {
        return None;
    }
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let max = set.parse().unwrap_or(2.0 * cores as f64);
    load()
        .filter(|l| *l > max)
        .map(|l| format!("load {l:.0} is above {max:.0}, so no more agents start"))
}

pub fn step(s: &S, a: &[String], io: &mut Io) -> R {
    let land = a.first().is_some_and(|x| x == "--land");
    if a.len() > usize::from(land) {
        return Err(die("usage: step [--land]"));
    }
    if !s.state.is_dir() {
        return Err(die(format!("no state dir: {}", s.state.display())));
    }
    let mut r = Round {
        cap: s.lane_cap()?.max(1) as usize,
        ..Round::default()
    };
    // Phase 0 lands a dead session's lanes before lanes-init clears the queue.
    if land {
        for (dir, kind) in [(GATE, "gate"), (MERGE_SYNC, "merge-sync")] {
            for (name, _) in s.files_in(dir) {
                r.out.push(format!("out\t{kind}\t{name}"));
            }
        }
        // A lane that finished a task since its last merge is on no queue yet.
        let mut fresh = BTreeSet::new();
        for lane in running(s) {
            if super::mergeq::ahead(s, &lane)? && super::lanes::queue_blocker(s, &lane)?.is_none() {
                fresh.insert(lane);
            }
        }
        merge(s, &mut r, &fresh);
        io.err.push_str(&r.err);
        let idle = r.run.is_empty();
        if idle && r.out.is_empty() {
            io.err.push_str("radin-state: nothing to land\n");
        }
        for l in r.info.iter().chain(if idle { &r.out } else { &r.run }) {
            let _ = writeln!(io.out, "{l}");
        }
        return Ok(i32::from(idle && r.out.is_empty()));
    }
    let mut queue = collect(s, &mut r)?;
    // Main mode has no merge per task: a lane is done only when `task-next` finds nothing in it.
    if s.lane_mode() != "lanes" {
        queue.clear();
    }
    // A task that runs alone keeps every other agent out until it reports.
    let alone = r
        .out
        .iter()
        .filter_map(|l| l.strip_prefix("out\ttask\t"))
        .any(|id| exclusive(s, id));
    if alone {
        r.cap = 0;
    }
    if let Some(why) = overload(s) {
        // One agent always runs, or nothing would call `step` again.
        r.cap = r.cap.min(r.out.len().max(1));
        r.say(&format!("wait\tmachine\t{why}"));
    }
    held(s, &mut r);
    let mut tried = BTreeSet::new();
    loop {
        let mut moved = merge(s, &mut r, &std::mem::take(&mut queue));
        while !r.full() {
            let (code, out) = call(s, &mut r, &["lane-next"]);
            for l in out.lines() {
                r.say(l);
            }
            if code != 0 {
                break;
            }
            moved = true;
        }
        let queued: BTreeSet<String> = super::mergeq::read(s).into_iter().map(|(e, _)| e).collect();
        for lane in running(s) {
            if r.busy.contains(&lane) || queued.contains(&lane) || r.full() {
                continue;
            }
            let (code, out) = call(s, &mut r, &["task-next", "--lane", &lane]);
            for l in out.lines().filter(|l| l.starts_with("blocked\t")) {
                r.say(l);
            }
            if code != 0 {
                if tried.insert(lane.clone()) {
                    queue.insert(lane);
                }
                continue;
            }
            let id = kv(&out, "id").to_string();
            r.busy.insert(lane.clone());
            hand_out(s, &mut r, &lane, &id, &line("task", &id, &out));
            moved = true;
        }
        if !moved && queue.is_empty() {
            break;
        }
    }
    let solo = r.run.is_empty() && r.out.is_empty();
    for (i, (lane, task)) in std::mem::take(&mut r.alone).into_iter().enumerate() {
        if solo && i == 0 {
            mark(s, TASK, field(&task, 1), &lane);
            r.run.push(task);
        } else {
            mark(s, EXCLUSIVE, field(&task, 1), &format!("{lane}\n{task}"));
        }
    }
    let mut code = 0;
    let mut tail = String::new();
    // Idle: every lane is merged or queued, so land the rest. No teardown: Phase 4.5
    // files fix entries that the next round must still pick.
    if r.run.is_empty() && !r.out.is_empty() {
        r.run.append(&mut r.out);
    } else if r.run.is_empty() {
        let (c, out) = call(s, &mut r, &["reconcile"]);
        tail = format!("{out}done\n");
        code = if c == 3 { 3 } else { 1 };
    }
    io.err.push_str(&r.err);
    for l in r.info.iter().chain(&r.run) {
        let _ = writeln!(io.out, "{l}");
    }
    io.out.push_str(&tail);
    Ok(code)
}
