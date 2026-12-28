use super::git::gt;
use super::mergeq::{base_of, status};
use super::store::{self, entry_json, get, read_lines};
use super::{arg, die, mkdir, write, S};
use crate::backlog::{Io, R};
use std::fmt::Write;

const ATTEMPTS: usize = 2;

#[derive(Debug, PartialEq)]
enum Gate {
    Run(usize),
    Green,
    Red(String),
}

fn derive(text: &str) -> Gate {
    let mut failed = 0;
    for l in text.lines() {
        match l.split_once('\t').unwrap_or((l, "")) {
            ("green", _) => return Gate::Green,
            ("fix", id) => return Gate::Red(id.into()),
            ("failed", _) => failed += 1,
            _ => {}
        }
    }
    Gate::Run(failed)
}

fn rel(epic: &str) -> String {
    format!("gate/{epic}")
}

fn records(s: &S, epic: &str, kind: &str) -> Vec<String> {
    s.read(&rel(epic))
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(k, _)| *k == kind)
        .map(|(_, v)| v.to_string())
        .collect()
}

fn add(s: &S, epic: &str, record: &str) {
    mkdir(s, "gate");
    store::append(&s.state.join(rel(epic)), &format!("{record}\n"));
}

/// The lane whose gate also checks `epic`: the first of its merge group, or `epic` itself.
pub(super) fn leader(s: &S, epic: &str) -> String {
    records(s, epic, "with")
        .pop()
        .unwrap_or_else(|| epic.to_string())
}

/// The merged lanes that the gate of `lead` checks, `lead` last: while it is queued, a lane of its
/// group can still read the verdict.
pub(super) fn group(s: &S, lead: &str) -> Vec<String> {
    let mut v: Vec<String> = super::mergeq::read(s)
        .into_iter()
        .filter(|(e, st)| st == "merged" && e != lead && leader(s, e) == lead)
        .map(|(e, _)| e)
        .collect();
    v.push(lead.to_string());
    v
}

/// True while another lane can merge into the group of `lead`: no gate ran or runs on it yet.
pub(super) fn open(s: &S, lead: &str) -> bool {
    !lead.starts_with("hotfix-")
        && !s.exists(&format!("{}/{lead}", super::step::GATE))
        && !records(s, lead, "from").is_empty()
        && derive(&s.read(&rel(lead))) == Gate::Run(0)
}

/// Puts a lane that merged on top of `lead` under the gate of `lead`. A prose lane is green already.
pub(super) fn join(s: &S, epic: &str, lead: &str, hash: &str) {
    if state_of(s, epic) == "run" {
        add(s, epic, &format!("with\t{lead}"));
        add(s, lead, &format!("merge\t{hash}"));
    }
}

/// `run`, `green` or `red`: the router's view of a merged lane's gate.
pub(super) fn state_of(s: &S, epic: &str) -> &'static str {
    match derive(&s.read(&rel(&leader(s, epic)))) {
        Gate::Run(_) => "run",
        Gate::Green => "green",
        Gate::Red(_) => "red",
    }
}

/// `from` is the base HEAD before the merge: a fast-forward leaves no merge commit to read the lane's range from.
pub(super) fn record_merge(s: &S, epic: &str, hash: &str, from: &str) {
    mkdir(s, "gate");
    let from = if from.is_empty() {
        String::new()
    } else {
        format!("from\t{from}\n")
    };
    write(s, &rel(epic), &format!("merge\t{hash}\n{from}"));
    if docs_only(s, epic, hash) {
        add(s, epic, "green");
        s.journal("gate-green", "", &format!("{epic} docs only"));
    }
}

/// True when the merge changed only prose, so no check of the lane gate reaches it. A hotfix lane
/// always runs its gate: that gate proves main is green again.
fn docs_only(s: &S, epic: &str, merge: &str) -> bool {
    let Some(from) = records(s, epic, "from").pop() else {
        return false;
    };
    let files = s.gt(&[
        "diff",
        "--name-only",
        "--no-renames",
        &format!("{from}..{merge}"),
    ]);
    !epic.starts_with("hotfix-")
        && !files.is_empty()
        && files.lines().all(super::lanes::is_doc)
        && !lane_high(s, epic, merge)
}

pub(super) fn record_green(s: &S, epic: &str) {
    mkdir(s, "gate");
    write(s, &rel(epic), "green\n");
}

/// The hotfix entry of a red main that no hotfix lane has closed yet.
pub(super) fn open_hotfix(s: &S) -> Option<String> {
    s.files_in("hotfix")
        .into_iter()
        .find(|(id, _)| s.read(&format!("hotfix/{id}")).trim() == "open")
        .map(|(id, _)| id)
}

pub(super) fn close_hotfix(s: &S, id: &str) {
    write(s, &format!("hotfix/{id}"), "closed\n");
}

fn flat(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ").trim().to_string()
}

/// Task ids of the lane's merged commits, oldest first.
fn lane_tasks(s: &S, epic: &str, merge: &str) -> Vec<String> {
    let range = match records(s, epic, "from").pop().filter(|f| !f.is_empty()) {
        Some(from) => format!("{from}..{merge}"),
        None => format!("{merge}^1..{merge}^2"),
    };
    let hashes = s.gt(&["rev-list", "--reverse", &range]);
    let rows = read_lines(&s.completed);
    let mut ids: Vec<String> = Vec::new();
    for h in hashes.lines() {
        for l in &rows {
            let (c, id) = (get(l, "commit"), get(l, "id"));
            if !c.is_empty() && h.starts_with(&c) && !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

/// True when a task of the merged lane reported `risk=high` in its commit trailer, edited a verification file, or removed tests or asserts or added a skip. A lint suppression alone is routine.
fn lane_high(s: &S, epic: &str, merge: &str) -> bool {
    let ids = lane_tasks(s, epic, merge);
    s.journal_lines().iter().any(|l| {
        ids.contains(&get(l, "id"))
            && (get(l, "event") == "verify-edit"
                || (get(l, "event") == "weakened"
                    && ["removed)", "skip added)"]
                        .iter()
                        .any(|k| get(l, "detail").contains(k)))
                || (get(l, "event") == "risk" && get(l, "detail") == "high"))
    })
}

fn file_fix(
    s: &S,
    epic: &str,
    merge: &str,
    failed: &[String],
    hot: bool,
) -> Result<String, crate::backlog::Fail> {
    let base = base_of(s)?;
    let ids = lane_tasks(s, epic, merge);
    let mut lanes = group(s, epic);
    lanes.rotate_right(1);
    let lanes = match lanes.len() {
        1 => format!("lane {epic}"),
        _ => format!("lanes {}", lanes.join(", ")),
    };
    let mut body = format!(
        "After {lanes} merged into {base} at {merge}, the gate on {base} stayed red through {ATTEMPTS} attempts. Fix forward. Never revert.\n\n**Introduced by:** {}\n\n**Failure:**\n",
        if ids.is_empty() { "no lane task matched".into() } else { ids.join(", ") }
    );
    for (i, f) in failed.iter().enumerate() {
        let _ = writeln!(body, "- attempt {}: {f}", i + 1);
    }
    let title = format!("Fix red {base} after lane {epic}");
    let accept = format!("full test suite, lint and format pass on {base}");
    let mut args = vec![
        "add",
        "fix",
        &title,
        "--complexity",
        "high",
        "--acceptance",
        &accept,
    ];
    if let Some(first) = ids.first() {
        args.extend(["--origin", first]);
    }
    let id = s.bl_must(&args, &body)?.trim().to_string();
    s.bl_must(&["set-priority", &id, "21"], "")?;
    let deps = "";
    store::append(
        &s.steps,
        &format!("{}\n", entry_json(&id, 0, "pending", "", deps, 0, 0, "")),
    );
    // A fix for a fix runs as a plain task, so it never pauses the queue twice.
    if hot {
        mkdir(s, "hotfix");
        write(s, &format!("hotfix/{id}"), "open\n");
    }
    add(s, epic, &format!("fix\t{id}"));
    s.journal("gate-red", "", &format!("{epic} {id}"));
    Ok(id)
}

pub fn lane_gate(s: &S, a: &[String], io: &mut Io) -> R {
    let epic = arg(a, 0);
    let (flag, line) = (arg(a, 1), arg(a, 2));
    let shape = match flag {
        "" => a.len() == 1,
        "--map" => a.len() == 2,
        "--report" => a.len() == 3,
        _ => false,
    };
    if epic.is_empty() || !shape {
        return Err(die(
            "usage: lane-gate <epic> [--map|--report \"<STATUS line>\"]",
        ));
    }
    if s.lane_mode() != "lanes" {
        return Ok(0);
    }
    if status(s, epic) != "merged" {
        return Err(die(format!("lane {epic} has not merged")));
    }
    let lead = leader(s, epic);
    let epic = lead.as_str();
    let state = derive(&s.read(&rel(epic)));
    let merge = records(s, epic, "merge").pop().unwrap_or_default();
    if matches!(flag, "--map" | "--report") && merge.is_empty() {
        return Err(die(format!("lane {epic} has no merge record")));
    }
    let need_run = || match &state {
        Gate::Run(n) => Ok(*n),
        _ => Err(die(format!("lane {epic} gate is {}", state_of(s, epic)))),
    };
    match flag {
        "" => {
            let _ = match &state {
                Gate::Green => writeln!(io.out, "green\t{epic}"),
                Gate::Red(id) => writeln!(io.out, "red\t{epic}\t{id}"),
                Gate::Run(n) => writeln!(io.out, "run\t{epic}\t{}", n + 1),
            };
            Ok(0)
        }
        "--map" => {
            let base = base_of(s)?;
            let tip = gt(&s.root, &["rev-parse", "--short=12", "HEAD"]);
            let _ = writeln!(io.out, "{base}\t{tip}\t{}\t{merge}", s.root.display());
            if let Some(from) = records(s, epic, "from").pop() {
                let _ = writeln!(io.out, "from\t{}", &from[..12.min(from.len())]);
            }
            for f in records(s, epic, "failed") {
                let _ = writeln!(io.out, "previous\t{f}");
            }
            if lane_high(s, epic, &merge) {
                let _ = writeln!(io.out, "risk\thigh");
            }
            Ok(0)
        }
        _ => {
            let failures = need_run()?;
            s.rm(&format!("{}/{epic}", super::step::GATE));
            if line
                .trim_matches('`')
                .trim_start()
                .starts_with("STATUS: SUCCESS")
            {
                add(s, epic, "green");
                s.journal("gate-green", "", epic);
                let _ = writeln!(io.out, "green\t{epic}");
                return Ok(0);
            }
            add(s, epic, &format!("failed\t{}", flat(line)));
            s.journal(
                "gate-failed",
                "",
                &format!("{epic} attempt {}", failures + 1),
            );
            if failures + 1 < ATTEMPTS {
                let _ = writeln!(io.out, "retry\t{epic}\t{}", failures + 2);
            } else {
                let failed = records(s, epic, "failed");
                let hotfix = epic.strip_prefix("hotfix-");
                let id = file_fix(s, epic, &merge, &failed, hotfix.is_none())?;
                if let Some(h) = hotfix {
                    close_hotfix(s, h);
                }
                let _ = writeln!(io.out, "red\t{epic}\t{id}");
            }
            Ok(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gate_state_derives_from_its_records() {
        assert_eq!(derive("merge\tabc\n"), Gate::Run(0));
        assert_eq!(derive("merge\tabc\nfailed\tx\n"), Gate::Run(1));
        assert_eq!(derive("merge\tabc\nfailed\tx\ngreen\n"), Gate::Green);
        assert_eq!(
            derive("merge\tabc\nfailed\ta\nfailed\tb\nfix\tid-1\n"),
            Gate::Red("id-1".into())
        );
        assert_eq!(flat("a\tb\nc"), "a b c");
    }
}
