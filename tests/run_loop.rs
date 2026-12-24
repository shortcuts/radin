//! Runs the whole Phase 4 lane loop through `state step` with scripted leaves, so a
//! change to any lane verb shows up as a changed trace. `make trace-batch` prints it.
mod common;
use common::W;
use std::path::Path;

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
            "done" => {}
            k if ["start", "wait", "blocked", "red"].contains(&k) => {}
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
    let mut fails = vec!["eb"];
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
            "gate eb",
            "gate eb",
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
    // One closing run covers the fix, and only once the fix has landed.
    assert_eq!(w.state(&["gate-done"]).code, 0);
    assert_eq!(w.state(&["gate-map"]).code, 1);
    play(&w, &r.out, &mut fails);
    while !{
        let r = w.state(&["step"]);
        play(&w, &r.out, &mut fails);
        r.out.ends_with("done\n")
    } {}
    let due = w.state(&["gate-map"]);
    assert_eq!(due.code, 0, "{}", due.all());
    let report = || w.state(&["report"]).out;
    assert!(report().contains("except 1 that landed after it: late-fix."));
    assert_eq!(w.state(&["gate-done"]).code, 0);
    assert_eq!(w.state(&["gate-map"]).code, 1);
    assert!(report().contains("late-fix. The closing run passed the full checks on them."));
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
