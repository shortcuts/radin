//! `step`: one round of the Phase 4 lane loop. It runs every deterministic verb of the
//! round itself and prints only the work a sub-agent or the router must do.
use super::{die, mkdir, write, S};
use crate::backlog::{Io, R};
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// A task `step` claimed but did not hand out: it waits on a sync agent or runs alone later.
const HELD: [&str; 2] = ["step/sync", "step/exclusive"];
/// Lanes whose task the router dispatched last round; each queues for merge after its report.
const REPORTED: &str = "step/lanes";

#[derive(Default)]
struct Round {
    /// Lines the router prints verbatim, each once.
    info: Vec<String>,
    /// Dispatch lines the router runs in one message.
    run: Vec<String>,
    /// `(lane, line)` of exclusive tasks claimed this round.
    alone: Vec<(String, String)>,
    /// Lanes that have a task out this round, so `task-next --lane` skips them.
    busy: BTreeSet<String>,
    /// Lanes of the tasks in `run`.
    sent: Vec<String>,
    /// Lanes whose gate agent is in `run`.
    gated: BTreeSet<String>,
    err: String,
}

impl Round {
    fn say(&mut self, l: &str) {
        if !l.is_empty() && !self.info.iter().any(|x| x == l) {
            self.info.push(l.to_string());
        }
    }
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

fn running(s: &S, r: &mut Round) -> Vec<String> {
    call(s, r, &["lanes-show"])
        .1
        .lines()
        .filter(|l| field(l, 0) == "lane" && field(l, 2) == "running")
        .map(|l| field(l, 1).to_string())
        .collect()
}

/// Routes the gate of a merged lane; true when the lane is done and the queue can move.
fn gate(s: &S, r: &mut Round, epic: &str) -> bool {
    let out = call(s, r, &["lane-gate", epic]).1;
    match field(&out, 0) {
        "green" => {
            call(s, r, &["lane-done", epic]);
            true
        }
        "red" => {
            r.say(out.trim_end());
            call(s, r, &["lane-done", epic]);
            true
        }
        "run" | "retry" if r.gated.insert(epic.to_string()) => {
            if let Some(p) = prompt(s, r, &["gate", "--lane", epic]) {
                r.run.push(line("gate", epic, &p));
            }
            false
        }
        _ => false,
    }
}

/// Queues `lanes`, then merges the queue head until it waits on an agent; true on any change.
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
        let out = call(s, r, &["lane-merge"]).1;
        let epic = field(&out, 1).to_string();
        match field(&out, 0) {
            "merged" | "waiting" if gate(s, r, &epic) => moved = true,
            "conflict" => {
                if let Some(p) = prompt(s, r, &["sync", "--lane", &epic, field(&out, 2)]) {
                    r.run.push(line("merge-sync", &epic, &p));
                }
                return moved;
            }
            _ => return moved,
        }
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
            mkdir(s, HELD[0]);
            write(
                s,
                &format!("{}/{id}", HELD[0]),
                &format!("{lane}\n{task}\n"),
            );
        }
    } else if code != 0 {
        r.say(out.trim_end());
    } else if exclusive(s, id) {
        r.alone.push((lane.to_string(), task.to_string()));
    } else {
        r.run.push(task.to_string());
        r.sent.push(lane.to_string());
    }
}

fn held(s: &S, r: &mut Round) {
    for dir in HELD {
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
            if dir == HELD[0] {
                s.rm(&rel);
                hand_out(s, r, lane, &id, task);
            } else {
                r.alone.push((lane.to_string(), task.to_string()));
                s.rm(&rel);
            }
        }
    }
}

pub fn step(s: &S, a: &[String], io: &mut Io) -> R {
    let land = a.first().is_some_and(|x| x == "--land");
    if a.len() > usize::from(land) {
        return Err(die("usage: step [--land]"));
    }
    if !s.state.is_dir() {
        return Err(die(format!("no state dir: {}", s.state.display())));
    }
    let mut r = Round::default();
    // Phase 0 lands a dead session's lanes before lanes-init clears the queue.
    if land {
        merge(s, &mut r, &BTreeSet::new());
        io.err.push_str(&r.err);
        for l in r.info.iter().chain(&r.run) {
            let _ = writeln!(io.out, "{l}");
        }
        return Ok(if r.run.is_empty() { 1 } else { 0 });
    }
    let mut queue: BTreeSet<String> = s.read(REPORTED).lines().map(String::from).collect();
    // Main mode has no merge per task: a lane is done only when `task-next` finds nothing in it.
    if s.lane_mode() != "lanes" {
        queue.clear();
    }
    held(s, &mut r);
    let mut tried = BTreeSet::new();
    loop {
        let mut moved = merge(s, &mut r, &std::mem::take(&mut queue));
        loop {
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
        for lane in running(s, &mut r) {
            if r.busy.contains(&lane) || queued.contains(&lane) {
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
    let solo = r.run.is_empty();
    for (i, (lane, task)) in std::mem::take(&mut r.alone).into_iter().enumerate() {
        if solo && i == 0 {
            r.run.push(task);
            r.sent.push(lane);
        } else {
            mkdir(s, HELD[1]);
            let rel = format!("{}/{}", HELD[1], field(&task, 1));
            write(s, &rel, &format!("{lane}\n{task}\n"));
        }
    }
    mkdir(s, "step");
    write(
        s,
        REPORTED,
        &r.sent.iter().map(|l| format!("{l}\n")).collect::<String>(),
    );
    let mut code = 0;
    let mut tail = String::new();
    // Idle: every lane is merged or queued, so land the rest. No teardown: Phase 4.5
    // files fix entries that the next round must still pick.
    if r.run.is_empty() {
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
