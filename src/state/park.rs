use super::git::{dirty_files, g, gt, gx, ok, stage_all};
use super::land::{ensure_lane_tree, prepare_commit};
use super::{arg, die, store, S};
use crate::backlog::{Fail, Io, R};
use std::fmt::Write;
use std::path::Path;

pub fn merge_in_progress(dir: &Path) -> bool {
    let p = gt(dir, &["rev-parse", "--git-path", "MERGE_HEAD"]);
    !p.is_empty() && dir.join(p).exists()
}

pub(super) fn conflicted(dir: &Path) -> bool {
    !gt(dir, &["diff", "--name-only", "--diff-filter=U"]).is_empty()
}

/// Rebases the lane onto the base before a task, or merges the base when the rebase conflicts; exit 3 leaves a conflicted merge for the merge agent.
pub fn lane_sync(s: &S, a: &[String], io: &mut Io) -> R {
    let id = arg(a, 0);
    let abort = arg(a, 1) == "--abort";
    if id.is_empty() || a.len() > 2 || (a.len() == 2 && !abort) {
        return Err(die("usage: lane-sync <id> [--abort]"));
    }
    if s.lane_mode() != "lanes" {
        return Ok(0);
    }
    let lane = super::lanes::task_epic(s, id)?;
    let dir = ensure_lane_tree(s, &lane, io)?;
    let mid = merge_in_progress(&dir);
    if abort {
        s.rm(&format!("{}/{id}", super::step::SYNC));
        if mid {
            g(&dir, &["merge", "--abort"]);
            let _ = writeln!(io.out, "aborted\t{lane}");
        } else {
            let _ = writeln!(io.out, "current\t{lane}");
        }
        return Ok(0);
    }
    sync_lane(s, &dir, &lane, id, io)
}

/// The sync step of `lane-sync` and of the merge queue; `id` tags the journal.
pub(super) fn sync_lane(s: &S, dir: &Path, lane: &str, id: &str, io: &mut Io) -> R {
    if merge_in_progress(dir) {
        if conflicted(dir) {
            let _ = writeln!(io.out, "conflict\t{lane}\t{}", dir.display());
            return Ok(3);
        }
        if !gx(dir, &["commit", "--no-verify", "--no-edit"], io) {
            return Err(die(format!("cannot finish the merge in {}", dir.display())));
        }
        return synced(s, dir, id, lane, io);
    }
    let base = s.resolve_base();
    if base.is_empty() {
        let _ = writeln!(io.out, "skipped\t{lane}\tno base branch");
        return Ok(0);
    }
    if ok(dir, &["merge-base", "--is-ancestor", &base, "HEAD"]) {
        let _ = writeln!(io.out, "current\t{lane}");
        return Ok(0);
    }
    prepare_commit(s, dir, id, io)?;
    if rebase_lane(s, dir, &base, io) {
        return synced(s, dir, id, lane, io);
    }
    let msg = format!("chore(lanes): merge {base} into radin/{lane}");
    if gx(
        dir,
        &["merge", "--no-verify", "--no-edit", "-m", &msg, &base],
        io,
    ) {
        return synced(s, dir, id, lane, io);
    }
    if merge_in_progress(dir) && conflicted(dir) {
        s.journal("lane-sync-conflict", id, &format!("{base} into {lane}"));
        let _ = writeln!(io.out, "conflict\t{lane}\t{}", dir.display());
        return Ok(3);
    }
    g(dir, &["merge", "--abort"]);
    Err(die(format!("cannot merge {base} into radin/{lane}")))
}

/// Replays the lane's own commits on the base so the base history stays linear; a conflict aborts and leaves the merge path to the merge agent.
/// Moves each recorded `commit` of `completed.json` with its rebased commit, because a done hash must stay reachable from the base.
fn rebase_lane(s: &S, dir: &Path, base: &str, io: &mut Io) -> bool {
    let range = format!("{base}..HEAD");
    let list = |d: &Path| {
        gt(d, &["rev-list", "--reverse", &range])
            .lines()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let old = list(dir);
    if old.is_empty() {
        return false;
    }
    if !gx(dir, &["rebase", "--no-verify", base], io) {
        g(dir, &["rebase", "--abort"]);
        return false;
    }
    let new = list(dir);
    if new.len() == old.len() {
        remap_completed(s, &old, &new);
    }
    true
}

fn remap_completed(s: &S, old: &[String], new: &[String]) {
    let moved: String = store::read_lines(&s.completed)
        .iter()
        .map(|l| {
            let h = store::get(l, "commit");
            let hit = old.iter().position(|o| h.len() >= 7 && o.starts_with(&h));
            let from = format!("\"commit\":\"{h}\"");
            match hit {
                Some(i) => format!(
                    "{}\n",
                    l.replacen(&from, &format!("\"commit\":\"{}\"", &new[i][..h.len()]), 1)
                ),
                None => format!("{l}\n"),
            }
        })
        .collect();
    let _ = store::write_atomic(&s.completed, &moved);
}

fn synced(s: &S, dir: &Path, id: &str, lane: &str, io: &mut Io) -> R {
    let h = gt(dir, &["rev-parse", "--short=12", "HEAD"]);
    s.journal("lane-sync", id, &format!("{lane} at {h}"));
    let _ = writeln!(io.out, "synced\t{lane}\t{h}");
    Ok(0)
}

/// Commits an unrecovered lane task's partial work on its lane, which lands it on the base with the lane's next merge.
pub fn park(s: &S, id: &str, reason: &str) -> Result<Option<String>, Fail> {
    let lane = s.task_lane(id);
    if lane.is_empty() {
        return Ok(None);
    }
    let base = s.read(&format!("lane-base/{id}")).trim().to_string();
    let dir = s.task_dir(id);
    if base.is_empty() || dir == s.root {
        return Ok(None);
    }
    s.rm(&format!("lane-base/{id}"));
    if dirty_files(&dir).is_empty() && gt(&dir, &["rev-parse", "HEAD"]) == base {
        s.journal("park-none", id, "no work since the lane base");
        return Ok(None);
    }
    if !dirty_files(&dir).is_empty() {
        stage_all(&dir);
        let subject = format!("wip({id}): unfinished, {reason}");
        if !ok(&dir, &["commit", "--no-verify", "-q", "-m", &subject]) {
            return Err(die(format!("cannot commit the partial work of {id}")));
        }
    }
    let tip = gt(&dir, &["rev-parse", "--short=12", "HEAD"]);
    let branch = format!("radin/{lane}");
    s.journal(
        "park",
        id,
        &format!("branch={branch} tip={tip} reason={reason}"),
    );
    s.entry_note(
        id,
        &format!(
            "{tip} holds the unfinished work on {branch}, which lands it on the base: {reason}"
        ),
    );
    Ok(Some(format!("parked\t{id}\t{branch}\t{tip}\n")))
}
