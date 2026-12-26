use super::gate;
use super::git::{commit_paths, dirty_files, g, gt, gx, ok, paths};
use super::land::{ensure_lane_tree, settle_checkout};
use super::park::{merge_in_progress, sync_lane};
use super::{arg, die, write, S};
use crate::backlog::{Io, R};
use std::fmt::Write;

fn parse(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(e, st)| (e.to_string(), st.to_string()))
        .collect()
}

pub(super) fn read(s: &S) -> Vec<(String, String)> {
    parse(&s.read("merge-queue"))
}

pub(super) fn save(s: &S, q: &[(String, String)]) {
    let text: String = q.iter().map(|(e, st)| format!("{e}\t{st}\n")).collect();
    write(s, "merge-queue", &text);
}

pub(super) fn set(s: &S, epic: &str, status: &str) {
    let q: Vec<_> = read(s)
        .into_iter()
        .map(|(e, st)| {
            let st = if e == epic { status.to_string() } else { st };
            (e, st)
        })
        .collect();
    save(s, &q);
}

pub(super) fn status(s: &S, epic: &str) -> String {
    read(s)
        .into_iter()
        .find(|(e, _)| e == epic)
        .map(|(_, st)| st)
        .unwrap_or_default()
}

pub(super) fn remove(s: &S, epic: &str) {
    let q: Vec<_> = read(s).into_iter().filter(|(e, _)| e != epic).collect();
    save(s, &q);
}

pub(super) fn enqueue(q: &mut Vec<(String, String)>, epic: &str, status: &str) {
    let row = (epic.to_string(), status.to_string());
    if epic.starts_with("hotfix-") {
        q.insert(0, row);
    } else {
        q.push(row);
    }
}

pub(super) fn base_of(s: &S) -> Result<String, crate::backlog::Fail> {
    let base = s.resolve_base();
    if base.is_empty() {
        return Err(die("no base branch"));
    }
    Ok(base)
}

/// A lane whose epic has no ready task joins the queue; a lane with nothing to merge is `merged` at once.
pub fn lane_queue(s: &S, a: &[String], io: &mut Io) -> R {
    let epic = arg(a, 0);
    if epic.is_empty() || a.len() > 1 {
        return Err(die("usage: lane-queue <epic>"));
    }
    if s.lane_mode() != "lanes" {
        return Ok(0);
    }
    let mut q = read(s);
    if let Some(i) = q.iter().position(|(e, _)| e == epic) {
        let _ = writeln!(io.out, "queued\t{epic}\t{}", i + 1);
        return Ok(0);
    }
    if let Some(why) = super::lanes::queue_blocker(s, epic)? {
        return Err(die(why));
    }
    let base = base_of(s)?;
    let branch = format!("radin/{epic}");
    let ahead = s.branch_exists(&branch)
        && s.gt(&["rev-list", "--count", &format!("{base}..{branch}")]) != "0";
    if !ahead {
        enqueue(&mut q, epic, "merged");
        save(s, &q);
        gate::record_green(s, epic);
        s.journal("lane-queue", "", &format!("{epic} empty"));
        let _ = writeln!(io.out, "empty\t{epic}");
        return Ok(0);
    }
    enqueue(&mut q, epic, "queued");
    save(s, &q);
    let pos = q.iter().position(|(e, _)| e == epic).map_or(0, |i| i + 1);
    s.journal("lane-queue", "", &format!("{epic} position {pos}"));
    let _ = writeln!(io.out, "queued\t{epic}\t{pos}");
    Ok(0)
}

/// Merges the head lane into the base, a fast-forward after the sync and a `chore(lanes)` merge commit only when the base moved again; exit 2 waits for the previous lane's `lane-done` or an open hotfix, exit 3 hands a conflict to the sync agent.
pub fn lane_merge(s: &S, a: &[String], io: &mut Io) -> R {
    let abort = arg(a, 0) == "--abort";
    if a.len() > 1 || (a.len() == 1 && !abort) {
        return Err(die("usage: lane-merge [--abort]"));
    }
    if s.lane_mode() != "lanes" {
        return Ok(1);
    }
    let q = read(s);
    let Some((epic, st)) = q.iter().find(|(_, st)| st != "held").cloned() else {
        return Ok(1);
    };
    if st == "merged" {
        let _ = writeln!(io.out, "waiting\t{epic}");
        return Ok(2);
    }
    if let Some(id) = gate::open_hotfix(s).filter(|id| epic != format!("hotfix-{id}")) {
        let _ = writeln!(io.out, "paused\t{epic}\t{id}");
        return Ok(2);
    }
    let dir = ensure_lane_tree(s, &epic, io)?;
    if abort {
        if merge_in_progress(&dir) {
            g(&dir, &["merge", "--abort"]);
        }
        s.rm(&format!("{}/{epic}", super::step::MERGE_SYNC));
        set(s, &epic, "held");
        s.journal("lane-held", "", &epic);
        let _ = writeln!(io.out, "held\t{epic}");
        return Ok(0);
    }
    if !merge_in_progress(&dir) && !dirty_files(&dir).is_empty() {
        return Err(die(format!("lane {epic} has uncommitted changes")));
    }
    let base = base_of(s)?;
    let branch = format!("radin/{epic}");
    if s.gt(&["branch", "--show-current"]) != base {
        settle_checkout(s, &base, io)?;
    }
    // A commit on the base goes in before the sync, so a conflict with it reaches the sync agent.
    for _ in 0..3 {
        let saved = save_overlap(s, &base, &branch, io)?;
        let mut sync = Io::default();
        let code = sync_lane(s, &dir, &epic, "", &mut sync)?;
        io.err.push_str(&sync.err);
        if code != 0 {
            io.out.push_str(&sync.out);
            return Ok(code);
        }
        if !saved && ok(&dir, &["merge-base", "--is-ancestor", &base, "HEAD"]) {
            break;
        }
    }
    let target = s.root.clone();
    let before = gt(&target, &["rev-parse", "HEAD"]);
    let msg = format!("chore(lanes): merge lane {epic}");
    if !gx(
        &target,
        &["merge", "--no-verify", "--no-edit", "-m", &msg, &branch],
        io,
    ) {
        g(&target, &["merge", "--abort"]);
        return Err(die(format!("cannot merge {branch} into {base}")));
    }
    set(s, &epic, "merged");
    let h = gt(&target, &["rev-parse", "--short=12", "HEAD"]);
    gate::record_merge(s, &epic, &h, &before);
    s.journal("lane-merge", "", &format!("{epic} at {h}"));
    let _ = writeln!(io.out, "merged\t{epic}\t{h}");
    Ok(0)
}

/// Commits the dirty files of the main checkout that the lane changes too, because git refuses to
/// merge over them. Every other dirty file stays as its owner left it.
fn save_overlap(
    s: &S,
    base: &str,
    branch: &str,
    io: &mut Io,
) -> Result<bool, crate::backlog::Fail> {
    let lane = paths(
        &s.root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            &format!("{base}...{branch}"),
        ],
    );
    let mut both = paths(
        &s.root,
        &["diff", "--name-only", "--no-renames", "-z", "HEAD"],
    );
    both.extend(paths(
        &s.root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    ));
    both.retain(|f| lane.contains(f) && !f.starts_with(".radin/"));
    if both.is_empty() {
        return Ok(false);
    }
    let body = format!(
        "radin committed these because {branch} changes the same files. Amend or split as needed."
    );
    if !commit_paths(&s.root, &both, &body) {
        return Err(die(format!(
            "cannot commit {} in the main checkout",
            both.join(", ")
        )));
    }
    let r = s.gt(&["rev-parse", "--short", "HEAD"]);
    s.journal(
        "wip-commit",
        "",
        &format!(
            "{r} in {} -- {branch} changes the same files",
            s.root.display()
        ),
    );
    let _ = writeln!(
        io.out,
        "committed\t-\t{} saved as {r}: uncommitted on {base}, and {branch} changes them",
        both.join(", ")
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn the_queue_keeps_file_order_and_drops_malformed_lines() {
        let q = parse("eb\tqueued\nbroken\nea\theld\n");
        assert_eq!(
            q,
            [("eb".into(), "queued".into()), ("ea".into(), "held".into())]
        );
    }
}
