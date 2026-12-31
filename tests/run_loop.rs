//! Runs the whole Phase 4 lane loop through `state step` with scripted leaves, so a
//! change to any lane verb shows up as a changed trace. `make trace-batch` prints it.
mod common;
use common::W;
use std::path::Path;

const DISPATCH: [&str; 4] = ["task", "gate", "sync", "merge-sync"];

fn dispatched(out: &str) -> Vec<String> {
    out.lines()
        .filter(|l| DISPATCH.contains(&l.split('\t').next().unwrap()))
        .map(String::from)
        .collect()
}

/// Ends the conflicted merge in `dir` the way a sync agent does.
fn resolve(w: &W, dir: &Path) {
    for f in w
        .git_at(dir, &["diff", "--name-only", "--diff-filter=U"])
        .lines()
    {
        std::fs::write(dir.join(f), "both\n").unwrap();
    }
    w.git_at(dir, &["add", "-A"]);
    w.git_at(dir, &["commit", "-q", "--no-edit"]);
}

fn build(w: &W, id: &str, files: &[(&str, &str)]) {
    let dir = w.prep_dir(id);
    let dir = Path::new(&dir);
    for (f, text) in files {
        std::fs::write(dir.join(f), text).unwrap();
    }
    w.git_at(dir, &["add", "-A"]);
    w.git_at(dir, &["commit", "-qm", id]);
    let h = w.git_at(dir, &["rev-parse", "--short=12", "HEAD"]);
    let st = format!("STATUS: SUCCESS — {h}; built: x; checks: test=pass, lint=pass");
    let r = w.state(&["task-report", id, &st]);
    assert_eq!(r.code, 0, "{}", r.all());
}

fn green(w: &W, lane: &str) {
    let st = "STATUS: SUCCESS — checks green";
    let r = w.state(&["lane-gate", lane, "--report", st]);
    assert_eq!(r.code, 0, "{}", r.all());
}

/// One task per epic, `<epic>-one`, and `doc.md` with nine lines on main.
fn lanes(cap: &'static str, epics: &[&str]) -> W {
    let w = W::new();
    w.cap.set(Some(cap));
    let mut rows = String::new();
    for (i, e) in epics.iter().enumerate() {
        assert_eq!(w.bl(&["epic-add", e], "").code, 0);
        let title = format!("{e} one");
        let r = w.bl(&["add", "fix", &title, "--epic", e], "body\n");
        assert_eq!(r.code, 0, "{}", r.all());
        rows += &format!("{e}-one\t{}\t\tpending\n", i + 1);
    }
    w.write("doc.md", &doc("1", "9"));
    w.git(&["add", "-A"]);
    w.git(&["commit", "-qm", "base"]);
    w.steps_init(&rows);
    assert_eq!(w.state(&["lanes-init"]).code, 0);
    w
}

fn doc(first: &str, last: &str) -> String {
    format!("{first}\n2\n3\n4\n5\n6\n7\n8\n{last}\n")
}

/// Plays every leaf a `step` line asks for; returns the trace of what it did.
fn play(w: &W, out: &str, gate_fails: &mut Vec<&str>) -> Vec<String> {
    let mut trace = Vec::new();
    for l in out.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        match f[0] {
            "task" => {
                let dir = w.prep_dir(f[1]);
                let file = Path::new(&dir).join(format!("{}.txt", f[1]));
                std::fs::write(&file, "x\n").unwrap();
                w.git_at(Path::new(&dir), &["add", "-A"]);
                w.git_at(Path::new(&dir), &["commit", "-qm", f[1]]);
                let h = w.git_at(Path::new(&dir), &["rev-parse", "--short=12", "HEAD"]);
                let st = format!("STATUS: SUCCESS — {h}; built: x; checks: test=pass, lint=pass");
                let r = w.state(&["task-report", f[1], &st]);
                assert_eq!(r.code, 0, "{}", r.all());
            }
            "gate" => {
                let st = if let Some(i) = gate_fails.iter().position(|e| *e == f[1]) {
                    gate_fails.remove(i);
                    "STATUS: FAILED — test, boom, no fix landed"
                } else {
                    "STATUS: SUCCESS — checks green at HEAD"
                };
                let r = w.state(&["lane-gate", f[1], "--report", st]);
                assert_eq!(r.code, 0, "{}", r.all());
            }
            "merge-sync" => {
                let dir = format!("{}-{}", w.p.display(), f[1]);
                resolve(w, Path::new(&dir));
                assert_eq!(w.state(&["sync-done", "merge-sync", f[1]]).code, 0);
            }
            "done" => {}
            k if [
                "start",
                "wait",
                "blocked",
                "red",
                "held",
                "committed",
                "out",
            ]
            .contains(&k) => {}
            "merged" | "removed" | "skipped" | "adopted" | "restored" | "follow-up" => {}
            _ => panic!("step printed an action no leaf plays: {l}"),
        }
        if !matches!(
            f[0],
            "merged" | "removed" | "skipped" | "adopted" | "restored" | "follow-up"
        ) {
            trace.push(
                format!("{} {}", f[0], f.get(1).unwrap_or(&""))
                    .trim_end()
                    .to_string(),
            );
        }
    }
    trace
}

#[test]
fn step_drives_two_lanes_through_tasks_merges_a_retried_gate_and_an_exclusive_task_to_done() {
    let w = W::new();
    w.cap.set(None);
    for e in ["ea", "eb"] {
        assert_eq!(w.bl(&["epic-add", e], "").code, 0);
    }
    for (t, e, deps) in [
        ("a one", "ea", ""),
        ("a two", "ea", "a-one"),
        ("b one", "eb", ""),
    ] {
        let mut a = vec!["add", "fix", t, "--epic", e];
        if !deps.is_empty() {
            a.extend(["--deps", deps]);
        }
        assert_eq!(w.bl(&a, "body\n").code, 0);
    }
    assert_eq!(w.bl(&["set-meta", "a-two", "exclusive", "yes"], "").code, 0);
    w.git(&["add", "-A"]);
    w.git(&["commit", "-qm", "backlog"]);
    w.steps_init("a-one\t1\t\tpending\na-two\t2\ta-one\tpending\nb-one\t3\t\tpending\n");
    assert_eq!(w.state(&["lanes-init"]).code, 0);
    let mut fails = vec!["ea"];
    let mut rounds = Vec::new();
    for _ in 0..12 {
        let r = w.state(&["step"]);
        let trace = play(&w, &r.out, &mut fails);
        rounds.push(trace.join(", "));
        if r.out.ends_with("done\n") {
            assert_eq!(r.code, 1, "{}", r.all());
            break;
        }
        assert_eq!(r.code, 0, "{}", r.all());
    }
    eprintln!("{}", rounds.join("\n"));
    assert_eq!(
        rounds,
        [
            "start ea, start eb, task a-one, task b-one",
            "gate ea",
            "gate ea",
            "task a-two",
            "gate ea",
            "done",
        ]
    );
    for f in ["a-one.txt", "a-two.txt", "b-one.txt"] {
        assert!(w.p.join(f).exists(), "{f} did not land on the base");
    }
    // Phase 4.5 files a fix and returns to the loop, which must still pick it.
    assert_eq!(w.bl(&["add", "fix", "late fix"], "body\n").code, 0);
    assert_eq!(w.state(&["gate-filed", "late-fix"]).code, 0);
    let r = w.state(&["step"]);
    assert!(r.out.contains("task\tlate-fix\t"), "{}", r.all());
    // The full checks run once, after the fix, and stay due until they pass.
    assert_eq!(w.state(&["gate-map"]).code, 0);
    play(&w, &r.out, &mut fails);
    while !{
        let r = w.state(&["step"]);
        play(&w, &r.out, &mut fails);
        r.out.ends_with("done\n")
    } {}
    let due = w.state(&["gate-map"]);
    assert_eq!(due.code, 0, "{}", due.all());
    let report = || w.state(&["report"]).out;
    assert_eq!(w.state(&["gate-done"]).code, 0);
    assert_eq!(w.state(&["gate-map"]).code, 1);
    assert!(report().contains("late-fix. The full checks passed on them."));
    let done = w.state(&["completed-list"]).out;
    for id in ["a-one", "a-two", "b-one"] {
        assert!(done.contains(id), "{id} not completed: {done}");
    }
}

#[test]
fn step_runs_a_whole_dependency_chain_on_the_main_checkout() {
    let w = W::new();
    w.cap.set(None);
    assert_eq!(w.bl(&["epic-add", "ea"], "").code, 0);
    for (t, deps) in [("c one", ""), ("c two", "c-one"), ("c three", "c-two")] {
        let mut a = vec!["add", "fix", t, "--epic", "ea"];
        if !deps.is_empty() {
            a.extend(["--deps", deps]);
        }
        assert_eq!(w.bl(&a, "body\n").code, 0);
    }
    w.git(&["add", "-A"]);
    w.git(&["commit", "-qm", "backlog"]);
    w.steps_init("c-one\t1\t\tpending\nc-two\t2\tc-one\tpending\nc-three\t3\tc-two\tpending\n");
    assert_eq!(w.state(&["lanes-init"]).code, 0);
    let mut rounds = Vec::new();
    for _ in 0..6 {
        let r = w.state(&["step"]);
        rounds.push(play(&w, &r.out, &mut Vec::new()).join(", "));
        if r.out.ends_with("done\n") {
            break;
        }
    }
    assert_eq!(
        rounds,
        ["start ea, task c-one", "task c-two", "task c-three", "done"]
    );
}

/// Leaves take different times, two lanes conflict and someone edits the main checkout. The
/// router calls `step` after each result, and once more for nothing.
#[test]
fn step_after_each_agent_merges_beside_running_leaves_and_starts_nothing_twice() {
    let w = lanes("3", &["ea", "eb", "ec", "ed"]);
    let minutes = |kind: &str, target: &str| match (kind, target) {
        ("task", "ea-one") => 2,
        ("task", "eb-one") => 5,
        ("task", "ec-one") => 20,
        ("task", _) => 4,
        _ => 1,
    };
    const FOREIGN: &str = "A  staged.md\n?? foreign.md";
    let mut now = 0;
    let mut out: Vec<(u32, String)> = Vec::new();
    let mut trace: Vec<String> = Vec::new();
    let mut started: Vec<String> = Vec::new();
    let mut merged_beside_a_leaf = false;
    loop {
        let r = w.state(&["step"]);
        assert!([0, 1].contains(&r.code), "{}", r.all());
        for l in dispatched(&r.out) {
            let f: Vec<&str> = l.split('\t').collect();
            let name = format!("{} {}", f[0], f[1]);
            assert!(!started.contains(&name), "{name} started twice");
            out.push((now + minutes(f[0], f[1]), name.clone()));
            started.push(name);
        }
        assert!(out.len() <= 3, "over the lane cap: {out:?}");
        if out.is_empty() {
            assert!(r.out.ends_with("done\n"), "{}", r.all());
            break;
        }
        let again = w.state(&["step"]);
        assert_eq!(dispatched(&again.out), [""; 0], "{}", again.all());
        assert!(!again.out.contains("done"), "{}", again.out);
        out.sort();
        let (at, name) = out.remove(0);
        now = at;
        trace.push(format!("{now} {name}"));
        let (kind, target) = name.split_once(' ').unwrap();
        match kind {
            "task" if target == "ed-one" => {
                build(&w, target, &[("doc.md", &doc("lane", "9"))]);
                // The lane changes `doc.md` too, but not `foreign.md`.
                w.write("doc.md", &doc("1", "someone else"));
                w.write("foreign.md", "someone else\n");
                w.write("staged.md", "someone else\n");
                w.git(&["add", "staged.md"]);
            }
            "task" if target == "ec-one" => build(&w, target, &[("c.txt", "c\n")]),
            "task" => build(&w, target, &[("same.txt", target)]),
            "gate" => {
                merged_beside_a_leaf |= out.iter().any(|(_, n)| n == "task ec-one");
                green(&w, target);
            }
            _ => {
                resolve(&w, Path::new(&format!("{}-{target}", w.p.display())));
                assert_eq!(w.state(&["sync-done", kind, target]).code, 0);
            }
        }
    }
    eprintln!("{}", trace.join("\n"));
    assert_eq!(
        trace,
        [
            "2 task ea-one",
            "3 gate ea",
            "5 task eb-one",
            "6 merge-sync eb",
            "7 gate eb",
            "7 task ed-one",
            "20 task ec-one",
            "21 gate ec",
        ]
    );
    assert!(merged_beside_a_leaf);
    assert_eq!(w.read("same.txt"), "both\n");
    assert_eq!(w.read("doc.md"), doc("lane", "someone else"));
    assert_eq!(w.git(&["status", "--porcelain"]), FOREIGN);
    let r = w.state(&["report"]);
    assert!(r.out.contains("2 uncommitted files in"), "{}", r.out);
    assert_eq!(w.git(&["status", "--porcelain"]), FOREIGN);
}

/// maintenance.4 and .6 of run r20261226T202343Z-98912: a synced lane, then a dirty main.
#[test]
fn a_wip_commit_before_the_merge_of_a_queued_lane_keeps_its_gate() {
    for land in [false, true] {
        let w = lanes("2", &["ea", "eb"]);
        w.state(&["step"]);
        build(&w, "ea-one", &[("same.txt", "a\n")]);
        w.state(&["step"]);
        build(
            &w,
            "eb-one",
            &[("same.txt", "b\n"), ("doc.md", &doc("lane", "9"))],
        );
        // Nothing merges under a gate, so `eb` joins the queue during it.
        w.state(&["step"]);
        green(&w, "ea");
        let step: &[&str] = if land { &["step", "--land"] } else { &["step"] };
        let r = w.state(step);
        assert_eq!(dispatched(&r.out).len(), 1, "one sync line: {}", r.out);
        assert!(r.out.starts_with("merge-sync\teb\t"), "{}", r.out);
        let r = w.state(step);
        assert_eq!((r.code, r.out.as_str()), (0, "out\tmerge-sync\teb\n"));
        resolve(&w, Path::new(&format!("{}-eb", w.p.display())));
        assert_eq!(w.state(&["sync-done", "merge-sync", "eb"]).code, 0);
        assert_eq!(w.state(&["sync-done", "merge-sync", "eb"]).code, 1);
        w.write("doc.md", &doc("1", "someone else"));
        let r = w.state(step);
        assert_eq!(r.code, 0, "{}", r.all());
        assert!(r.out.starts_with("committed\t-\tdoc.md "), "{}", r.out);
        assert!(r.out.contains("\ngate\teb\t"), "{}", r.out);
        assert_eq!(w.read("doc.md"), doc("lane", "someone else"));
    }
}

/// The foreign edit and the lane change the same line: the sync agent gets it, never main.
#[test]
fn a_foreign_edit_that_conflicts_with_the_lane_goes_to_the_sync_agent() {
    let w = lanes("2", &["ea", "eb"]);
    w.state(&["step"]);
    build(&w, "ea-one", &[("doc.md", &doc("lane", "9"))]);
    w.write("doc.md", &doc("someone else", "9"));
    let r = w.state(&["step"]);
    assert!(r.out.contains("\nmerge-sync\tea\t"), "{}", r.all());
    assert_eq!(w.read("doc.md"), doc("someone else", "9"));
    assert_eq!(w.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_lane_that_cannot_merge_is_held_and_the_next_lane_merges() {
    let w = lanes("2", &["ea", "eb"]);
    w.state(&["step"]);
    build(&w, "ea-one", &[("a.txt", "a\n")]);
    build(&w, "eb-one", &[("b.txt", "b\n")]);
    let ea = format!("{}-ea", w.p.display());
    std::fs::write(Path::new(&ea).join("scratch"), "left by a leaf\n").unwrap();
    let r = w.state(&["step"]);
    assert!(r.out.contains("held\tea\t"), "{}", r.all());
    assert_eq!(dispatched(&r.out).len(), 1, "{}", r.out);
    assert!(r.out.contains("gate\teb\t"), "{}", r.out);
}

#[test]
fn a_task_in_its_debug_or_fact_pass_keeps_its_lane_until_the_rerun_reports() {
    for status in [
        "STATUS: FAILED — boom",
        "STATUS: BLOCKED (FACT) — which api",
    ] {
        let w = lanes("2", &["ea", "eb"]);
        w.state(&["step"]);
        w.prep_dir("ea-one");
        assert_eq!(w.state(&["task-report", "ea-one", status]).code, 0);
        let r = w.state(&["step"]);
        assert_eq!(r.out, "out\ttask\tea-one\nout\ttask\teb-one\n", "{status}");
        assert_eq!(w.state(&["task-next", "ea-one"]).code, 0);
        build(&w, "ea-one", &[("a.txt", "a\n")]);
        let r = w.state(&["step"]);
        assert!(r.out.starts_with("gate\tea\t"), "{status}: {}", r.out);
    }
}

#[test]
fn preflight_forgets_the_agents_of_a_dead_session() {
    let w = lanes("2", &["ea", "eb"]);
    w.state(&["step"]);
    build(&w, "ea-one", &[("a.txt", "a\n")]);
    assert!(w.state(&["step"]).out.contains("gate\tea\t"));
    assert_eq!(w.state(&["preflight"]).code, 0);
    let r = w.state(&["step", "--land"]);
    assert_eq!((r.code, dispatched(&r.out).len()), (0, 1), "{}", r.out);
}

const SPLIT: &str = "STATUS: SPLIT — 200 files\nslice: chore: drop maze; files: src/maze; size: low; do: delete it\nslice: chore: drop rooms; files: src/rooms; size: low; do: delete it\n";

/// Commits `prep.txt` in the task's tree, then hands the task back as two slices.
fn split(w: &W, id: &str) {
    let dir = w.prep_dir(id);
    let dir = Path::new(&dir);
    std::fs::write(dir.join("prep.txt"), "x\n").unwrap();
    w.git_at(dir, &["add", "-A"]);
    w.git_at(dir, &["commit", "-qm", "prep"]);
    let r = w.state_in(&["task-status", id], SPLIT);
    assert_eq!(r.code, 0, "{}", r.all());
    let r = w.state(&["task-report", id]);
    assert!(r.out.ends_with("next\tcontinue\n"), "{}", r.all());
}

fn rounds_to_done(w: &W) -> Vec<String> {
    let mut rounds = Vec::new();
    for _ in 0..12 {
        let r = w.state(&["step"]);
        rounds.push(play(w, &r.out, &mut Vec::new()).join(", "));
        if r.out.ends_with("done\n") {
            break;
        }
    }
    rounds
}

#[test]
fn a_split_task_on_the_main_checkout_runs_its_slices_beside_each_other_then_closes() {
    let w = lanes("4", &["ea"]);
    assert_eq!(w.read(".radin/state/lane-mode"), "main\n");
    assert!(w.state(&["step"]).out.contains("task\tea-one\t"));
    split(&w, "ea-one");
    let r = w.state(&["step"]);
    assert_eq!(dispatched(&r.out).len(), 2, "{}", r.all());
    build(&w, "drop-maze", &[("maze.txt", "x\n")]);
    assert!(w.state(&["step"]).out.contains("gate\tea.1\t"));
    build(&w, "drop-rooms", &[("rooms.txt", "x\n")]);
    // `drop-rooms` is done but not on the base yet, so the closing task waits.
    let r = w.state(&["step"]);
    assert_eq!(dispatched(&r.out), [""; 0], "{}", r.all());
    green(&w, "ea.1");
    assert_eq!(
        rounds_to_done(&w),
        ["start ea.3, gate ea.2, task ea-one", "gate ea.3", "done"]
    );
    for f in ["maze.txt", "rooms.txt", "ea-one.txt"] {
        assert!(w.p.join(f).exists(), "{f} did not land on the base");
    }
    let slice = w.state_in(&["task-status", "drop-maze"], SPLIT);
    assert_eq!(slice.code, 1, "a slice split again: {}", slice.all());
}

#[test]
fn slices_wait_until_the_commits_of_their_split_task_are_on_the_base() {
    let w = lanes("2", &["ea", "eb"]);
    let r = w.state(&["step"]);
    assert!(r.out.contains("task\tea-one\t"), "{}", r.all());
    split(&w, "ea-one");
    let r = w.state(&["step"]);
    assert_eq!(dispatched(&r.out).len(), 1, "{}", r.all());
    assert!(r.out.contains("gate\tea\t"), "{}", r.all());
    green(&w, "ea");
    let r = w.state(&["step"]);
    assert!(r.out.contains("task\tdrop-maze\t"), "{}", r.all());
    let tree = w.prep_dir("drop-maze");
    assert!(Path::new(&tree).join("prep.txt").exists());
}

#[test]
fn lanes_that_finish_during_a_gate_share_the_next_gate() {
    let w = lanes("4", &["ea", "eb", "ec", "ed"]);
    w.state(&["step"]);
    build(&w, "ea-one", &[("a.txt", "a\n"), ("same.txt", "a\n")]);
    assert!(w.state(&["step"]).out.contains("gate\tea\t"));
    build(&w, "eb-one", &[("b.txt", "b\n")]);
    build(&w, "ec-one", &[("same.txt", "c\n")]);
    build(&w, "ed-one", &[("d.txt", "d\n")]);
    let r = w.state(&["step"]);
    assert_eq!(dispatched(&r.out), [""; 0], "{}", r.all());
    assert!(!w.p.join("b.txt").exists(), "main moved under a gate");
    green(&w, "ea");
    // `ec` conflicts, so its sync agent runs beside the gate of the other two.
    let r = w.state(&["step"]);
    let kinds: Vec<String> = dispatched(&r.out)
        .iter()
        .map(|l| l.split('\t').take(2).collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(kinds, ["merge-sync ec", "gate eb"], "{}", r.all());
    assert!(w.p.join("b.txt").exists() && w.p.join("d.txt").exists());
    let fail = "STATUS: FAILED — lint red";
    assert_eq!(
        w.state(&["lane-gate", "eb", "--report", fail]).out,
        "retry\teb\t2\n"
    );
    // The retry keeps its range: a lane that is ready now waits for the next gate.
    resolve(&w, Path::new(&format!("{}-ec", w.p.display())));
    assert_eq!(w.state(&["sync-done", "merge-sync", "ec"]).code, 0);
    let r = w.state(&["step"]);
    assert_eq!(dispatched(&r.out).len(), 1, "{}", r.all());
    assert!(r.out.contains("gate\teb\t"), "{}", r.all());
    let r = w.state(&["lane-gate", "eb", "--report", fail]);
    let id = r.out.trim().rsplit('\t').next().unwrap().to_string();
    let body = std::fs::read_to_string(w.task_file(&id)).unwrap();
    assert!(body.starts_with("After lanes eb, ed merged into"), "{body}");
    assert!(
        body.contains("**Introduced by:** eb-one, ed-one\n"),
        "{body}"
    );
    // A `lane-done` that failed after the group leader left must not strand its lane.
    assert_eq!(w.state(&["lane-done", "eb"]).code, 0);
    w.state(&["step"]);
    for lane in ["eb", "ed"] {
        assert_eq!(w.read(&format!(".radin/state/lanes/{lane}")), "done\n");
    }
}

#[test]
fn a_lane_that_waits_for_its_gate_gives_its_slot_to_the_next_candidate() {
    let w = lanes("2", &["ea", "eb", "ec"]);
    for e in ["ea", "eb"] {
        let (title, id) = (format!("{e} two"), format!("{e}-two"));
        let first = format!("{e}-one");
        let add = ["add", "fix", &title, "--epic", e, "--deps", &first];
        assert_eq!(w.bl(&add, "body\n").code, 0);
        assert_eq!(w.state(&["step-add", &id]).code, 0);
    }
    w.state(&["step"]);
    build(&w, "ea-one", &[("a.txt", "a\n")]);
    assert!(w.state(&["step"]).out.contains("gate\tea\t"));
    build(&w, "eb-one", &[("b.txt", "b\n")]);
    // Both lanes have a next task, but `ea` waits for its gate and `eb` for its merge.
    let r = w.state(&["step"]);
    assert_eq!(dispatched(&r.out).len(), 1, "{}", r.all());
    assert!(r.out.contains("task\tec-one\t"), "{}", r.all());
}

fn add_ea_two(w: &W, deps: &[&str]) {
    let mut a = vec!["add", "fix", "ea two", "--epic", "ea"];
    a.extend(deps);
    let r = w.bl(&a, "body\n");
    assert_eq!(r.code, 0, "{}", r.all());
    assert_eq!(w.state(&["step-add", "ea-two"]).code, 0);
}

/// maintenance.8 of run r20261230T154400Z-12281: the lane ended while its last task waited on another lane.
#[test]
fn a_done_lane_whose_blocked_task_becomes_ready_runs_again_and_merges() {
    for by_name in [false, true] {
        let w = lanes("2", &["ea", "eb"]);
        w.state(&["step"]);
        add_ea_two(&w, &["--deps", "eb-one"]);
        build(&w, "ea-one", &[("a.txt", "a\n")]);
        w.state(&["step"]);
        green(&w, "ea");
        w.state(&["step"]);
        assert_eq!(w.read(".radin/state/lanes/ea"), "done\n");
        build(&w, "eb-one", &[("b.txt", "b\n")]);
        if by_name {
            let r = w.state(&["task-next", "ea-two"]);
            assert_eq!(r.code, 0, "{}", r.all());
            build(&w, "ea-two", &[("ea-two.txt", "x\n")]);
        }
        rounds_to_done(&w);
        assert!(w.exists("ea-two.txt"), "by name: {by_name}");
    }
}

#[test]
fn a_task_claimed_by_name_during_the_gate_of_its_lane_still_merges() {
    for reported in [false, true] {
        let w = lanes("3", &["ea", "eb"]);
        w.state(&["step"]);
        build(&w, "ea-one", &[("a.txt", "a\n")]);
        w.state(&["step"]);
        add_ea_two(&w, &[]);
        assert_eq!(w.state(&["task-next", "ea-two"]).code, 0);
        let two = || build(&w, "ea-two", &[("ea-two.txt", "x\n")]);
        if reported {
            two();
        }
        green(&w, "ea");
        w.state(&["step"]);
        if !reported {
            two();
        }
        build(&w, "eb-one", &[("b.txt", "b\n")]);
        rounds_to_done(&w);
        assert!(w.exists("ea-two.txt"), "reported: {reported}");
    }
}

/// Four lanes once drew sprites and each ran the same render suite.
#[test]
fn a_check_two_tasks_hand_over_reaches_the_session_gate_once_they_land() {
    let w = lanes("2", &["ea", "eb"]);
    w.bl(&["set-meta", "ea-one", "acceptance", "the ship draws"], "");
    w.state(&["step"]);
    let hand = |id: &str, what: &str| w.state(&["gate-check", id, "make render", what]);
    assert_eq!(hand("nope", "x").code, 1);
    for (id, what) in [
        ("ea-one", "the ship draws"),
        ("ea-one", "the ship draws"),
        ("eb-one", "the rock\tdraws"),
    ] {
        let r = hand(id, what);
        assert_eq!(r.code, 0, "{}", r.all());
    }
    w.state(&["gate-check", "ea-one", "make e2e", "the level loads"]);
    assert_eq!(w.state(&["gate-check"]).code, 1, "nothing landed yet");
    build(&w, "ea-one", &[("a.txt", "a\n")]);
    build(&w, "eb-one", &[("b.txt", "b\n")]);
    let want = "make render\tea-one\tthe ship draws\nmake render\teb-one\tthe rock draws\nmake e2e\tea-one\tthe level loads\n";
    assert_eq!(w.state(&["gate-check"]).out, want);
    let report = w.state(&["report"]).out;
    assert!(!report.contains("no measured Fact line"), "{report}");
    assert!(
        report.contains("not passed yet:\n- make render: ea-one — the ship draws\n"),
        "{report}"
    );
    rounds_to_done(&w);
    w.state(&["gate-done"]);
    assert_eq!(w.state(&["gate-check"]).code, 1);
}

#[test]
fn a_task_whose_dependency_is_done_can_split_or_wait_on_a_new_prerequisite() {
    for prerequisite in [false, true] {
        let w = lanes("2", &["ea", "eb"]);
        w.state(&["step"]);
        add_ea_two(&w, &["--deps", "ea-one"]);
        build(&w, "ea-one", &[("a.txt", "a\n")]);
        w.state(&["step"]);
        green(&w, "ea");
        let r = w.state(&["step"]);
        assert!(r.out.contains("task\tea-two\t"), "{}", r.all());
        if prerequisite {
            w.prep_dir("ea-two");
            let st = "STATUS: BLOCKED (PREREQUISITE) — fix: add the kit; needs: a kit in src/kit";
            let r = w.state(&["task-report", "ea-two", st]);
            assert!(r.out.contains("waits on prerequisite"), "{}", r.all());
        } else {
            split(&w, "ea-two");
        }
    }
}

/// maintenance.17 finished its last task, and `--land` left its commits off the base.
#[test]
fn land_queues_an_idle_lane_with_new_commits_and_says_when_nothing_is_left() {
    let w = lanes("2", &["ea", "eb"]);
    w.state(&["step"]);
    build(&w, "ea-one", &[("a.txt", "a\n")]);
    let r = w.state(&["step", "--land"]);
    assert!(r.out.contains("gate\tea\t"), "{}", r.all());
    green(&w, "ea");
    let r = w.state(&["step", "--land"]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "eb still works");
    assert!(r.err.contains("nothing to land"), "{}", r.err);
}

#[test]
fn an_overloaded_machine_gets_no_second_agent() {
    let w = lanes("2", &["ea", "eb"]);
    w.max_load.set("-1");
    let r = w.state(&["step"]);
    assert_eq!(dispatched(&r.out).len(), 1, "{}", r.all());
    assert!(r.out.contains("wait\tmachine\tload "), "{}", r.out);
    w.max_load.set("off");
    let r = w.state(&["step"]);
    assert!(r.out.contains("task\teb-one\t"), "{}", r.all());
}
