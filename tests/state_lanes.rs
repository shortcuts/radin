mod common;
use common::W;
use std::path::Path;

fn epics(w: &W) {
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
    w.steps_init("a-one\t1\t\tpending\na-two\t2\ta-one\tpending\nb-one\t3\t\tpending\n");
}

fn merged(w: &W, epic: &str) {
    w.write(".radin/state/merge-queue", &format!("{epic}\tmerged\n"));
    w.write(&format!(".radin/state/gate/{epic}"), "green\n");
}

#[test]
fn lanes_init_picks_the_mode_and_resets_lane_markers() {
    let w = W::new();
    epics(&w);
    w.write(".radin/state/lanes/stale", "running\n");
    let r = w.state(&["lanes-init"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (
            0,
            "mode\tlanes\ncap\t2\nlane\tea\twaiting\t2\nlane\teb\twaiting\t1\n"
        )
    );
    assert_eq!(w.read(".radin/state/lane-mode"), "lanes\n");
    assert!(!w.exists(".radin/state/lanes/stale"));
    assert_eq!(w.bl(&["epic-set-deps", "eb", "ea"], "").code, 0);
    let r = w.state(&["lanes-init"]);
    assert!(r.out.starts_with("mode\tmain\ncap\t2\n"), "{}", r.out);
    assert_eq!(w.state(&["session-set", "no"]).code, 0);
    assert_eq!(
        w.read(".radin/state/session.json"),
        "{\"parallel\":false}\n"
    );
    assert_eq!(w.bl(&["epic-set-deps", "eb", "--none"], "").code, 0);
    let r = w.state(&["lanes-init"]);
    assert!(r.out.starts_with("mode\tmain\n"), "{}", r.out);
    assert_eq!(w.state(&["session-get"]).out, "parallel\tno\n");
}

#[test]
fn lanes_init_rejects_epics_whose_tasks_depend_on_each_other() {
    let w = W::new();
    epics(&w);
    w.steps_init("a-one\t1\tb-one\tpending\nb-one\t3\ta-one\tpending\n");
    let r = w.state(&["lanes-init"]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (
            1,
            "radin-state: epic dependency cycle: ea waits for eb (task a-one depends on b-one); eb waits for ea (task b-one depends on a-one)\n"
        )
    );
}

fn tracked_epic(w: &W) {
    w.cap.set(None);
    assert_eq!(w.bl(&["epic-add", "ea"], "").code, 0);
    for (t, deps) in [("a one", ""), ("a two", "a-one"), ("a three", "")] {
        let mut a = vec!["add", "fix", t, "--epic", "ea"];
        if !deps.is_empty() {
            a.extend(["--deps", deps]);
        }
        assert_eq!(w.bl(&a, "body\n").code, 0);
    }
    w.steps_init("a-one\t1\t\tpending\na-two\t2\ta-one\tpending\na-three\t3\t\tpending\n");
}

#[test]
fn one_epic_splits_into_tracks_that_run_beside_each_other() {
    let w = W::new();
    tracked_epic(&w);
    let r = w.state(&["lanes-init"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (
            0,
            "mode\tlanes\ncap\t2\nlane\tea.1\twaiting\t2\nlane\tea.2\twaiting\t1\n"
        )
    );
    assert_eq!(w.state(&["lane-next"]).out, "start\tea.1\n");
    let r = w.state(&["lane-next"]);
    assert_eq!((r.code, r.out.as_str()), (0, "start\tea.2\n"));
    let r = w.state(&["task-next", "--lane", "ea.2"]);
    assert!(r.out.starts_with("id\ta-three\n"), "{}", r.all());
    let r = w.state(&["task-next", "--lane", "ea.1"]);
    assert!(r.out.starts_with("id\ta-one\n"), "{}", r.all());
    assert_eq!(
        w.bl(&["add", "fix", "a four", "--epic", "ea"], "body\n")
            .code,
        0
    );
    assert_eq!(w.state(&["gate-filed", "a-four"]).code, 0);
    assert_eq!(w.state(&["task-lane", "a-four"]).out, "ea.3\n");
}

#[test]
fn lanes_plan_reads_the_backlog_and_leaves_no_run_state() {
    // The backlog of `W` holds one task, `t-one`.
    let w = W::new();
    for (t, deps) in [("one", ""), ("two", "one"), ("three", "")] {
        let mut a = vec!["add", "fix", t];
        if !deps.is_empty() {
            a.extend(["--deps", deps]);
        }
        assert_eq!(w.bl(&a, "body\n").code, 0);
    }
    let r = w.state(&["lanes-plan"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (
            0,
            "tasks\t4\ncap\t4\nrounds\t2\nbest\t1\nchain\tone > two\n"
        ),
        "{}",
        r.err
    );
    assert!(!w.exists(".radin/state/lane-mode"));
}

#[test]
fn the_docs_epic_stacks_its_independent_tasks_on_one_lane() {
    let w = W::new();
    epics(&w);
    assert_eq!(w.bl(&["epic-add", "docs"], "").code, 0);
    for t in ["d one", "d two"] {
        let r = w.bl(&["add", "chore", t, "--epic", "docs"], "body\n");
        assert_eq!(r.code, 0, "{}", r.all());
    }
    w.steps_init("a-one\t1\t\tpending\nd-one\t2\t\tpending\nd-two\t3\t\tpending\n");
    assert_eq!(
        w.state(&["lanes-init"]).out,
        "mode\tlanes\ncap\t2\nlane\tea\twaiting\t1\nlane\tdocs\twaiting\t2\n"
    );
}

#[test]
fn a_merged_lane_runs_on_when_its_next_task_still_shows_the_old_dependency_block() {
    let w = W::new();
    epics(&w);
    clean_root(&w);
    w.state(&["lanes-init"]);
    w.state(&["lane-next"]);
    finish_lane_task(&w, "a-one", "a1.txt");
    let steps = w.read(".radin/state/BACKLOG_STEPS.json");
    let stale = steps
        .lines()
        .map(|l| {
            if l.contains("\"id\":\"a-two\"") {
                l.replace(
                    "\"status\":\"pending\",\"reason\":\"\"",
                    "\"status\":\"blocked\",\"reason\":\"dependency\"",
                )
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(stale, steps.trim_end());
    w.write(".radin/state/BACKLOG_STEPS.json", &format!("{stale}\n"));
    w.state(&["lane-queue", "ea"]);
    let r = w.state(&["lane-merge"]);
    assert!(r.out.starts_with("merged\tea\t"), "{}", r.all());
    w.state(&["lane-gate", "ea", "--report", "STATUS: SUCCESS — ok"]);
    assert_eq!(w.state(&["lane-done", "ea"]).code, 0);
    let shown = w.state(&["lanes-show"]).out;
    assert!(shown.contains("lane\tea\trunning\t"), "{shown}");
}

#[test]
fn a_track_splits_into_new_tracks_once_its_shared_dependency_is_done() {
    let w = W::new();
    w.cap.set(None);
    assert_eq!(w.bl(&["epic-add", "ea"], "").code, 0);
    for (t, deps) in [("hub", ""), ("x", "hub"), ("y", "hub"), ("o", "")] {
        let mut a = vec!["add", "fix", t, "--epic", "ea"];
        if !deps.is_empty() {
            a.extend(["--deps", deps]);
        }
        assert_eq!(w.bl(&a, "body\n").code, 0);
    }
    w.steps_init("hub\t1\t\tpending\nx\t2\thub\tpending\ny\t3\thub\tpending\no\t4\t\tpending\n");
    w.state(&["lanes-init"]);
    assert_eq!(w.state(&["lane-next"]).out, "start\tea.1\n");
    let hash = w.git(&["rev-parse", "--short=12", "HEAD"]);
    let r = w.state(&["task-done", "hub", &hash]);
    assert_eq!(r.code, 0, "{}", r.all());
    let r = w.state(&["task-next", "--lane", "ea.1"]);
    assert_eq!(r.code, 1, "{}", r.all());
    let shown = w.state(&["lanes-show"]).out;
    assert!(
        shown.contains("lane\tea.3\twaiting\t1\nlane\tea.4\twaiting\t1\n"),
        "{shown}"
    );
}

#[test]
fn tracks_merge_into_main_and_each_passes_its_own_gate() {
    let w = W::new();
    tracked_epic(&w);
    clean_root(&w);
    w.state(&["lanes-init"]);
    w.state(&["lane-next"]);
    w.state(&["lane-next"]);
    let t1 = lane_tree(&w, "a-one");
    let a3 = w.git_at(
        &finish_lane_task(&w, "a-three", "a3.txt"),
        &["rev-parse", "HEAD"],
    );
    assert_eq!(w.state(&["lane-queue", "ea.2"]).out, "queued\tea.2\t1\n");
    let r = w.state(&["lane-merge"]);
    assert!(r.out.starts_with("merged\tea.2\t"), "{}", r.all());
    assert!(w.git_ok(&["merge-base", "--is-ancestor", &a3, "HEAD"]));
    assert_eq!(w.state(&["lane-gate", "ea.2"]).out, "run\tea.2\t1\n");
    w.state(&["lane-gate", "ea.2", "--report", "STATUS: SUCCESS — ok"]);
    assert_eq!(w.state(&["lane-done", "ea.2"]).out, "");
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/ea.2"]));
    finish_lane_task(&w, "a-one", "a1.txt");
    let r = w.state(&["lane-sync", "a-two"]);
    assert!(r.out.starts_with("synced\tea.1\t"), "{}", r.all());
    assert!(t1.join("a3.txt").exists());
    finish_lane_task(&w, "a-two", "a2.txt");
    w.state(&["lane-queue", "ea.1"]);
    let r = w.state(&["lane-merge"]);
    assert!(r.out.starts_with("merged\tea.1\t"), "{}", r.all());
    w.state(&["lane-gate", "ea.1", "--report", "STATUS: SUCCESS — ok"]);
    assert_eq!(w.state(&["lane-done", "ea.1"]).out, "");
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/ea"]));
    assert!(!w.state(&["lanes-show"]).out.contains("lane\tea\t"));
    assert_eq!(w.state(&["lane-merge"]).code, 1);
}

#[test]
fn a_track_task_files_its_prerequisite_in_the_epic() {
    let w = W::new();
    tracked_epic(&w);
    clean_root(&w);
    w.state(&["lanes-init"]);
    assert_eq!(w.state(&["task-lane", "a-three"]).out, "ea.2\n");
    let r = w.state(&[
        "task-report",
        "a-three",
        "STATUS: BLOCKED (PREREQUISITE) — fix: add seed; needs: Seed in src/seed.rs",
    ]);
    assert!(
        r.out.contains("waits on prerequisite add-seed"),
        "{}",
        w.state(&["steps-list"]).out
    );
    assert!(w.state(&["task-lane", "add-seed"]).out.starts_with("ea."));
}

#[test]
fn lane_next_fills_slots_and_waits_for_merges() {
    let w = W::new();
    epics(&w);
    w.state(&["lanes-init"]);
    let r = w.state(&["lane-next"]);
    assert_eq!((r.code, r.out.as_str()), (0, "start\tea\n"));
    let r = w.state(&["lane-next"]);
    assert_eq!((r.code, r.out.as_str()), (0, "start\teb\n"));
    let r = w.state(&["lane-next"]);
    assert_eq!((r.code, r.out.as_str()), (1, ""));
    merged(&w, "ea");
    assert_eq!(w.state(&["lane-done", "ea"]).code, 0);
    assert_eq!(w.state(&["lane-next"]).code, 1);
    assert_eq!(w.state(&["lane-next", "--cleared", "eb"]).code, 1);
}

#[test]
fn lane_next_holds_an_epic_whose_tasks_name_a_file_a_running_epic_names() {
    let w = W::new();
    for (e, t, loc) in [
        ("ea", "a one", "src/a.rs"),
        ("eb", "b one", "src/b.rs"),
        ("ec", "c one", "src/a.rs"),
        ("ed", "d one", ""),
    ] {
        assert_eq!(w.bl(&["epic-add", e], "").code, 0);
        let mut a = vec!["add", "fix", t, "--epic", e];
        if !loc.is_empty() {
            a.extend(["--location", loc]);
        }
        assert_eq!(w.bl(&a, "body\n").code, 0);
    }
    w.steps_init(
        "a-one\t1\t\tpending\nb-one\t2\t\tpending\nc-one\t3\t\tpending\nd-one\t4\t\tpending\n",
    );
    w.state(&["lanes-init"]);
    assert_eq!(w.state(&["lane-next"]).out, "start\tea\n");
    let r = w.state(&["lane-next"]);
    assert_eq!((r.code, r.out.as_str()), (0, "start\teb\n"));
    let r = w.state(&["lane-next"]);
    assert_eq!((r.code, r.out.as_str()), (0, "start\ted\n"));
    let r = w.state(&["lane-next"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (1, "wait\tec\tshares src/a.rs with lane ea\n")
    );
    let t = w.tele.borrow().join("\n");
    assert!(
        t.contains("judged epic=ec with=ea verdict=no reason=shares src/a.rs"),
        "{t}"
    );
}

#[test]
fn lane_next_compares_the_open_tasks_of_the_two_lanes_and_skips_docs() {
    let w = W::new();
    for (e, t, loc) in [
        ("ea", "a one", "docs/decisions.md"),
        ("ea", "a two", "src/x.rs"),
        ("eb", "b one", "src/x.rs"),
        ("ec", "c one", "docs/decisions.md"),
    ] {
        w.bl(&["epic-add", e], "");
        let a = ["add", "fix", t, "--epic", e, "--location", loc];
        assert_eq!(w.bl(&a, "body\n").code, 0);
    }
    w.steps_init(
        "a-one\t1\t\tpending\nb-one\t2\t\tpending\nc-one\t3\t\tpending\na-two\t4\t\tpending\n",
    );
    w.state(&["lanes-init"]);
    assert_eq!(w.state(&["lane-next"]).out, "start\tea.1\n");
    // `ea.2` names src/x.rs too, but it does not run.
    assert_eq!(w.state(&["lane-next"]).out, "start\teb\n");
    assert_eq!(w.state(&["lane-next"]).out, "start\tec\n");
}

#[test]
fn a_lane_of_only_deferred_tasks_is_never_started() {
    let w = W::new();
    epics(&w);
    assert_eq!(
        w.state(&[
            "set-status",
            "b-one",
            "blocked",
            "--reason",
            "deferred",
            "q?"
        ])
        .code,
        0
    );
    w.steps_init("a-one\t1\t\tpending\na-two\t2\ta-one\tpending\nb-one\t3\t\tpending\n");
    w.state(&["lanes-init"]);
    assert_eq!(w.state(&["lane-next"]).out, "start\tea\n");
    assert_eq!(w.state(&["lane-next"]).code, 1);
}

#[test]
fn a_dependent_epic_starts_only_after_its_dependency_lane_is_done() {
    let w = W::new();
    epics(&w);
    w.bl(&["epic-set-deps", "eb", "ea"], "");
    w.state(&["lanes-init"]);
    assert_eq!(w.state(&["lane-next"]).out, "start\tea\n");
    let r = w.state(&["lane-next"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (1, "wait\teb\twaits for epic ea (running)\n")
    );
    merged(&w, "ea");
    w.state(&["set-status", "a-one", "failed", "boom"]);
    assert_eq!(w.state(&["lane-done", "ea"]).code, 0);
    assert_eq!(w.state(&["lane-next"]).out, "start\teb\n");
}

#[test]
fn lane_done_needs_a_running_lane_and_lanes_show_lists_states() {
    let w = W::new();
    epics(&w);
    assert_eq!(w.state(&["lanes-show"]).out, "mode\tmain\n");
    w.state(&["lanes-init"]);
    let r = w.state(&["lane-done", "ea"]);
    assert_eq!(r.code, 1);
    assert_eq!(r.err, "radin-state: lane ea is not running\n");
    w.state(&["lane-next"]);
    assert_eq!(
        w.state(&["lanes-show"]).out,
        "mode\tlanes\ncap\t2\nlane\tea\trunning\t2\nlane\teb\twaiting\t1\n"
    );
    let r = w.state(&["lane-done", "ea"]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (1, "radin-state: lane ea has not merged\n")
    );
    merged(&w, "ea");
    w.state(&["set-status", "a-one", "failed", "boom"]);
    w.state(&["lane-done", "ea"]);
    assert_eq!(
        w.state(&["lanes-show"]).out.lines().nth(2),
        Some("lane\tea\tdone\t2")
    );
}

#[test]
fn prepare_works_on_main_in_main_mode_and_in_the_lane_worktree_in_lanes_mode() {
    let w = W::new();
    epics(&w);
    let base = w.base();
    w.lane_mode("main");
    assert_eq!(w.prep_dir("a-one"), w.p.to_string_lossy());
    assert!(w.git(&["branch", "--list", "radin/*"]).is_empty());
    assert_eq!(
        w.state(&["task-dir", "a-one"]).out,
        format!("{}\n", w.p.display())
    );
    w.lane_mode("lanes");
    let wt = format!("{}-ea", w.p.display());
    assert_eq!(w.prep_dir("a-one"), wt);
    assert_eq!(w.state(&["task-dir", "a-one"]).out, format!("{wt}\n"));
    assert_eq!(
        w.git_at(Path::new(&wt), &["branch", "--show-current"]),
        "radin/ea"
    );
    assert_eq!(w.prep_dir("a-two"), wt);
    assert_eq!(w.state(&["task-dir", "a-two"]).out, format!("{wt}\n"));
    let eb = format!("{}-eb", w.p.display());
    assert_eq!(w.prep_dir("b-one"), eb);
    assert_eq!(w.base(), base);
    std::fs::create_dir_all(format!("{}-maintenance/x", w.p.display())).unwrap();
    let r = w.state(&["prepare", "t-one"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err.contains("exists but is not a registered worktree"),
        "{}",
        r.err
    );
}

#[test]
fn a_lane_task_is_done_at_its_lane_commit_with_its_epic_and_acceptance() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    let wt = w.prep_dir("a-one");
    std::fs::write(Path::new(&wt).join("a.txt"), "a\n").unwrap();
    w.git_at(Path::new(&wt), &["add", "a.txt"]);
    w.git_at(Path::new(&wt), &["commit", "-qm", "feat: a-one"]);
    let hash = w.git_at(Path::new(&wt), &["rev-parse", "--short=12", "HEAD"]);
    let r = w.state(&["task-done", "a-one", &hash]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(!r.all().contains("unmerged"), "{}", r.all());
    let r = w.state(&["completed-show", "a-one"]);
    assert_eq!(r.code, 0, "{}", r.all());
    let shown = r.out;
    assert!(shown.contains(&hash), "{shown}");
    assert!(shown.contains("branch\tradin/ea\n"), "{shown}");
    assert!(shown.contains(&format!("worktree\t{wt}\n")), "{shown}");
    assert!(shown.contains("\nepic\tea\n"), "{shown}");
    assert!(shown.contains("\nacceptance\t"), "{shown}");
}

fn commit_in(w: &W, dir: &Path, file: &str, text: &str) -> String {
    std::fs::write(dir.join(file), text).unwrap();
    w.git_at(dir, &["add", file]);
    w.git_at(dir, &["commit", "-qm", &format!("edit {file}")]);
    w.git_at(dir, &["rev-parse", "HEAD"])
}

fn lane_tree(w: &W, id: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(w.prep_dir(id))
}

#[test]
fn lane_sync_merges_main_into_the_lane_only_when_main_moved() {
    let w = W::new();
    epics(&w);
    w.lane_mode("main");
    let r = w.state(&["lane-sync", "a-one"]);
    assert_eq!((r.code, r.out.as_str()), (0, ""));
    w.lane_mode("lanes");
    assert_eq!(w.state(&["lane-sync", "a-one"]).out, "current\tea\n");
    commit_in(&w, &w.p, "m.txt", "main\n");
    let r = w.state(&["lane-sync", "a-one"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.starts_with("synced\tea\t"), "{}", r.out);
    let wt = std::path::PathBuf::from(format!("{}-ea", w.p.display()));
    assert_eq!(std::fs::read_to_string(wt.join("m.txt")).unwrap(), "main\n");
    assert_eq!(w.state(&["lane-sync", "a-one"]).out, "current\tea\n");
}

#[test]
fn lane_sync_rebases_a_lane_with_work_and_follows_its_done_hash() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    let wt = lane_tree(&w, "a-one");
    commit_in(&w, &wt, "a.txt", "a\n");
    let old = w.git_at(&wt, &["rev-parse", "--short=12", "HEAD"]);
    assert_eq!(w.state(&["task-done", "a-one", &old]).code, 0);
    commit_in(&w, &w.p, "m.txt", "main\n");
    let r = w.state(&["lane-sync", "a-two"]);
    assert!(r.out.starts_with("synced\tea\t"), "{}", r.all());
    assert_eq!(w.git_at(&wt, &["rev-list", "--merges", "main..HEAD"]), "");
    let new = w.git_at(&wt, &["rev-parse", "--short=12", "HEAD"]);
    assert_ne!(old, new);
    let shown = w.state(&["completed-show", "a-one"]).out;
    assert!(shown.contains(&new) && !shown.contains(&old), "{shown}");
}

#[test]
fn lane_sync_hands_a_conflict_to_the_merge_agent_and_finishes_or_aborts() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    w.state(&["lane-sync", "a-one"]);
    let wt = std::path::PathBuf::from(format!("{}-ea", w.p.display()));
    commit_in(&w, &wt, "c.txt", "lane\n");
    commit_in(&w, &w.p, "c.txt", "main\n");
    let r = w.state(&["lane-sync", "a-one"]);
    assert_eq!(r.code, 3, "{}", r.all());
    assert_eq!(r.out, format!("conflict\tea\t{}\n", wt.display()));
    assert!(
        w.git_at(&wt, &["rev-parse", "-q", "--verify", "MERGE_HEAD"])
            .len()
            > 7
    );
    let r = w.state(&["prepare", "a-one"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("has a merge in progress"), "{}", r.err);
    assert_eq!(w.state(&["lane-sync", "a-one"]).code, 3);
    std::fs::write(wt.join("c.txt"), "both\n").unwrap();
    w.git_at(&wt, &["add", "c.txt"]);
    let r = w.state(&["lane-sync", "a-one"]);
    assert!(r.out.starts_with("synced\tea\t"), "{}", r.all());
    commit_in(&w, &wt, "c.txt", "lane2\n");
    commit_in(&w, &w.p, "c.txt", "main2\n");
    assert_eq!(w.state(&["lane-sync", "a-one"]).code, 3);
    assert_eq!(
        w.state(&["lane-sync", "a-one", "--abort"]).out,
        "aborted\tea\n"
    );
    assert_eq!(w.git_at(&wt, &["status", "--porcelain"]), "");
    assert_eq!(
        w.state(&["lane-sync", "a-one", "--abort"]).out,
        "current\tea\n"
    );
}

#[test]
fn an_unrecovered_lane_task_keeps_its_work_on_the_lane() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    let wt = lane_tree(&w, "a-one");
    let before = w.git_at(&wt, &["rev-parse", "HEAD"]);
    assert_eq!(
        w.read(".radin/state/lane-base/a-one"),
        format!("{before}\n")
    );
    let work = commit_in(&w, &wt, "w.txt", "partial\n");
    let line = "STATUS: FAILED — boom";
    assert_eq!(w.state(&["task-report", "a-one", line]).code, 0);
    let r = w.state(&["task-report", "a-one", line]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.contains("parked\ta-one\tradin/ea\t"), "{}", r.out);
    assert_eq!(w.git_at(&wt, &["rev-parse", "HEAD"]), work);
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/wip/a-one"]));
    assert!(!w.exists(".radin/state/lane-base/a-one"));
    let rep = w.state(&["report"]);
    assert!(
        rep.out
            .contains("Unfinished, landed with its lane:\n- a one — radin/ea at ")
            && rep.out.contains(": boom"),
        "{}",
        rep.all()
    );
    assert!(!w.state(&["leftovers"]).out.contains("wip"));
}

#[test]
fn park_fires_on_inconclusive_and_set_status_but_not_on_blocked_clarify() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    let wt = lane_tree(&w, "a-one");
    commit_in(&w, &wt, "one.txt", "1\n");
    let r = w.state(&["set-status", "a-one", "blocked", "need a human"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(wt.join("one.txt").exists());
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/wip/a-one"]));
    lane_tree(&w, "a-two");
    let two = commit_in(&w, &wt, "two.txt", "2\n");
    let r = w.state(&["task-report", "a-two", "STATUS: INCONCLUSIVE — no device"]);
    assert!(r.out.contains("parked\ta-two\tradin/ea\t"), "{}", r.all());
    assert_eq!(w.git_at(&wt, &["rev-parse", "HEAD"]), two);
    lane_tree(&w, "b-one");
    let eb = std::path::PathBuf::from(format!("{}-eb", w.p.display()));
    commit_in(&w, &eb, "b.txt", "b\n");
    w.state(&[
        "task-report",
        "b-one",
        "STATUS: BLOCKED (FACT) — which api?",
    ]);
    assert!(eb.join("b.txt").exists());
    assert!(!w
        .state(&["journal-tail", "50"])
        .out
        .contains("\"id\":\"b-one\",\"detail\":\"branch="));
}

/// A `radin/wip/<id>` branch an older radin parked, with the lane reset under it.
fn legacy_wip(w: &W, wt: &Path, id: &str) {
    let before = w.git_at(wt, &["rev-parse", "HEAD"]);
    commit_in(w, wt, "w.txt", "wip\n");
    w.git_at(wt, &["branch", &format!("radin/wip/{id}")]);
    w.git_at(wt, &["reset", "-q", "--hard", &before]);
}

#[test]
fn prepare_resumes_a_parked_task_from_its_wip_branch() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    let wt = lane_tree(&w, "a-one");
    legacy_wip(&w, &wt, "a-one");
    let other = commit_in(&w, &wt, "w.txt", "other\n");
    let r = w.state(&["prepare", "a-one"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains("resume of a-one from radin/wip/a-one conflicts with the lane"),
        "{}",
        r.err
    );
    assert!(w.git_ok(&["rev-parse", "--verify", "-q", "radin/wip/a-one"]));
    assert_eq!(w.git_at(&wt, &["status", "--porcelain"]), "");
    w.git_at(&wt, &["reset", "-q", "--hard", &format!("{other}~1")]);
    let r = w.state(&["prepare", "a-one"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert_eq!(std::fs::read_to_string(wt.join("w.txt")).unwrap(), "wip\n");
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/wip/a-one"]));
    assert!(w
        .state(&["journal-tail", "20"])
        .out
        .contains("\"event\":\"resume\""));
}

#[test]
fn park_keeps_the_marker_across_a_retry() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    let wt = lane_tree(&w, "a-one");
    let first = w.read(".radin/state/lane-base/a-one");
    commit_in(&w, &wt, "x.txt", "x\n");
    lane_tree(&w, "a-one");
    assert_eq!(w.read(".radin/state/lane-base/a-one"), first);
}

fn finish_lane_task(w: &W, id: &str, file: &str) -> std::path::PathBuf {
    let wt = lane_tree(w, id);
    let hash = commit_in(w, &wt, file, "x\n");
    assert_eq!(w.state(&["task-done", id, &hash[..12]]).code, 0);
    wt
}

fn clean_root(w: &W) {
    w.git(&["add", "-A"]);
    w.git(&["commit", "-qm", "track the ignore file"]);
}

fn run_lane(w: &W, epic: &str) {
    w.write(&format!(".radin/state/lanes/{epic}"), "running\n");
}

/// Turns the seed into a repo that shares its backlog through git.
fn track_radin(w: &W) {
    w.write(".gitignore", "!.radin\n");
    clean_root(w);
}

#[test]
fn a_tracked_backlog_is_committed_when_the_task_lands_on_the_checkout() {
    let w = W::new();
    track_radin(&w);
    let hash = commit_in(&w, &w.p, "a.txt", "a\n");
    w.write("theirs.txt", "x\n");
    w.git(&["add", "theirs.txt"]);
    let r = w.state(&["task-done", "t-one", &hash[..12]]);
    assert_eq!(r.code, 0, "{}", r.all());
    // Another agent's staged file stays staged and out of the commit.
    assert_eq!(w.git(&["status", "--porcelain"]), "A  theirs.txt");
    assert_eq!(w.git(&["rev-parse", "HEAD^"]), hash);
    assert!(w
        .git(&["show", "HEAD:.radin/state/completed.json"])
        .contains("t-one"));
}

#[test]
fn a_tracked_backlog_is_committed_when_the_lane_merges_and_not_before() {
    let w = W::new();
    epics(&w);
    track_radin(&w);
    w.state(&["lanes-init"]);
    run_lane(&w, "ea");
    let before = w.git(&["rev-parse", "HEAD"]);
    finish_lane_task(&w, "a-one", "a1.txt");
    assert_eq!(w.git(&["rev-parse", "HEAD"]), before);
    w.state(&["lane-queue", "ea"]);
    let r = w.state(&["lane-merge"]);
    assert!(r.out.starts_with("merged\tea\t"), "{}", r.all());
    assert_eq!(w.git(&["status", "--porcelain"]), "");
    let line = w.git(&["show", "HEAD:.radin/state/completed.json"]);
    let code = w.git(&["rev-parse", "--short=12", "HEAD^"]);
    assert!(line.contains(&code), "{line} {code}");
}

#[test]
fn a_lane_merges_after_each_task_and_runs_on_while_it_has_a_ready_task() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    let wt = finish_lane_task(&w, "a-one", "a1.txt");
    assert_eq!(w.state(&["lane-queue", "ea"]).out, "queued\tea\t1\n");
    assert_eq!(w.state(&["task-next", "--lane", "ea"]).code, 1);
    assert!(w.state(&["lane-merge"]).out.starts_with("merged\tea\t"));
    assert!(w.p.join("a1.txt").exists());
    w.state(&["lane-gate", "ea", "--report", "STATUS: SUCCESS — ok"]);
    let r = w.state(&["lane-done", "ea"]);
    assert_eq!((r.code, r.out.as_str()), (0, ""), "{}", r.all());
    assert!(w.state(&["lanes-show"]).out.contains("lane\tea\trunning\t"));
    assert!(wt.is_dir());
    let r = w.state(&["task-next", "--lane", "ea"]);
    assert!(r.out.starts_with("id\ta-two\n"), "{}", r.all());
    finish_lane_task(&w, "a-two", "a2.txt");
    queue_and_merge(&w, "ea");
    w.state(&["lane-gate", "ea", "--report", "STATUS: SUCCESS — ok"]);
    assert_eq!(w.state(&["lane-done", "ea"]).code, 0);
    assert!(!w.state(&["lanes-show"]).out.contains("lane\tea\t"));
    assert!(!wt.is_dir());
    let map = w.state(&["gate-map"]).out;
    assert!(map.starts_with(&format!("{}\t", w.base())), "{map}");
}

#[test]
fn lane_queue_queues_lanes_in_order() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    run_lane(&w, "eb");
    assert_eq!(w.state(&["lane-queue"]).code, 1);
    finish_lane_task(&w, "a-one", "a1.txt");
    finish_lane_task(&w, "a-two", "a2.txt");
    let r = w.state(&["lane-queue", "ea"]);
    assert_eq!((r.code, r.out.as_str()), (0, "queued\tea\t1\n"));
    assert_eq!(w.state(&["lane-queue", "ea"]).out, "queued\tea\t1\n");
    finish_lane_task(&w, "b-one", "b1.txt");
    assert_eq!(w.state(&["lane-queue", "eb"]).out, "queued\teb\t2\n");
    assert_eq!(
        w.read(".radin/state/merge-queue"),
        "ea\tqueued\neb\tqueued\n"
    );
    let r = w.state(&["lane-queue", "zz"]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (1, "radin-state: lane zz is not running\n")
    );
}

#[test]
fn lane_queue_marks_a_lane_with_no_commit_merged_and_main_mode_prints_nothing() {
    let w = W::new();
    epics(&w);
    w.lane_mode("main");
    let r = w.state(&["lane-queue", "ea"]);
    assert_eq!((r.code, r.out.as_str()), (0, ""));
    assert_eq!(w.state(&["lane-merge"]).code, 1);
    w.lane_mode("lanes");
    run_lane(&w, "eb");
    w.state(&["set-status", "b-one", "failed", "boom"]);
    let r = w.state(&["lane-queue", "eb"]);
    assert_eq!((r.code, r.out.as_str()), (0, "empty\teb\n"), "{}", r.all());
    assert_eq!(w.read(".radin/state/merge-queue"), "eb\tmerged\n");
}

#[test]
fn lane_merge_fast_forwards_one_lane_at_a_time_and_lane_done_frees_the_queue() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    run_lane(&w, "eb");
    let ea = finish_lane_task(&w, "a-one", "a1.txt");
    finish_lane_task(&w, "a-two", "a2.txt");
    let a2 = w.git_at(&ea, &["rev-parse", "HEAD"]);
    finish_lane_task(&w, "b-one", "b1.txt");
    w.state(&["lane-queue", "ea"]);
    w.state(&["lane-queue", "eb"]);
    std::fs::write(ea.join("late.txt"), "not committed\n").unwrap();
    let r = w.state(&["lane-merge"]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (1, "radin-state: lane ea has uncommitted changes\n")
    );
    std::fs::remove_file(ea.join("late.txt")).unwrap();
    let r = w.state(&["lane-merge"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.starts_with("merged\tea\t"), "{}", r.out);
    assert_eq!(
        w.git(&["rev-list", "--parents", "-n1", "HEAD"])
            .split(' ')
            .count(),
        2
    );
    assert!(w.git_ok(&["merge-base", "--is-ancestor", &a2, "HEAD"]));
    w.write(".radin/state/step/gate/ea", "");
    let r = w.state(&["lane-merge"]);
    assert_eq!((r.code, r.out.as_str()), (2, "waiting\tea\n"));
    assert!(!w.git_ok(&["merge-base", "--is-ancestor", "radin/eb", "HEAD"]));
    let gate = w.state(&[
        "lane-gate",
        "ea",
        "--report",
        "STATUS: SUCCESS — checks green",
    ]);
    assert_eq!(gate.out, "green\tea\n");
    let r = w.state(&["lane-done", "ea"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(!ea.exists());
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/ea"]));
    assert_eq!(w.read(".radin/state/merge-queue"), "eb\tqueued\n");
    let r = w.state(&["lane-merge"]);
    assert!(r.out.starts_with("merged\teb\t"), "{}", r.all());
    assert!(w.git_ok(&["merge-base", "--is-ancestor", "radin/eb", "HEAD"]));
    w.state(&["lane-gate", "eb", "--report", "STATUS: SUCCESS — ok"]);
    assert_eq!(w.state(&["lane-done", "eb"]).code, 0);
    assert_eq!(w.state(&["lane-merge"]).code, 1);
}

#[test]
fn lane_merge_hands_a_conflict_to_the_sync_agent_and_a_held_lane_yields_the_queue() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    run_lane(&w, "eb");
    let ea = finish_lane_task(&w, "a-one", "c.txt");
    finish_lane_task(&w, "a-two", "a2.txt");
    finish_lane_task(&w, "b-one", "b1.txt");
    commit_in(&w, &w.p, "c.txt", "main\n");
    w.state(&["lane-queue", "ea"]);
    w.state(&["lane-queue", "eb"]);
    let r = w.state(&["lane-merge"]);
    assert_eq!(r.code, 3, "{}", r.all());
    assert_eq!(r.out, format!("conflict\tea\t{}\n", ea.display()));
    assert_eq!(w.state(&["lane-merge"]).code, 3);
    assert!(!w.git_ok(&["merge-base", "--is-ancestor", "radin/ea", "HEAD"]));
    let r = w.state(&["lane-merge", "--abort"]);
    assert_eq!((r.code, r.out.as_str()), (0, "held\tea\n"));
    assert_eq!(w.git_at(&ea, &["status", "--porcelain"]), "");
    assert_eq!(w.read(".radin/state/merge-queue"), "ea\theld\neb\tqueued\n");
    let r = w.state(&["lane-merge"]);
    assert!(r.out.starts_with("merged\teb\t"), "{}", r.all());
}

#[test]
fn a_resolved_conflict_merges_on_the_next_call() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    let ea = finish_lane_task(&w, "a-one", "c.txt");
    finish_lane_task(&w, "a-two", "a2.txt");
    commit_in(&w, &w.p, "c.txt", "main\n");
    w.state(&["lane-queue", "ea"]);
    assert_eq!(w.state(&["lane-merge"]).code, 3);
    std::fs::write(ea.join("c.txt"), "both\n").unwrap();
    w.git_at(&ea, &["add", "c.txt"]);
    let r = w.state(&["lane-merge"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.starts_with("merged\tea\t"), "{}", r.out);
    assert_eq!(
        std::fs::read_to_string(w.p.join("c.txt")).unwrap(),
        "both\n"
    );
}

#[test]
fn reconcile_leaves_a_running_lane_branch_alone_and_lanes_init_drops_the_queue() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    finish_lane_task(&w, "a-one", "a1.txt");
    let r = w.state(&["reconcile"]);
    assert!(r.out.contains("skipped\tradin/ea\tlane\n"), "{}", r.all());
    assert!(w.git_ok(&["rev-parse", "--verify", "-q", "radin/ea"]));
    merged(&w, "ea");
    w.state(&["lanes-init"]);
    assert!(!w.exists(".radin/state/merge-queue"));
}

fn queue_and_merge(w: &W, epic: &str) -> String {
    assert_eq!(w.state(&["lane-queue", epic]).code, 0);
    let r = w.state(&["lane-merge"]);
    assert_eq!(r.code, 0, "{}", r.all());
    r.out.trim().rsplit('\t').next().unwrap().to_string()
}

fn merged_ea(w: &W) -> String {
    epics(w);
    w.lane_mode("lanes");
    clean_root(w);
    run_lane(w, "ea");
    finish_lane_task(w, "a-one", "a1.txt");
    finish_lane_task(w, "a-two", "a2.txt");
    queue_and_merge(w, "ea")
}

const FAIL: &str = "STATUS: FAILED — lint\tred";

fn red_ea(w: &W) -> String {
    merged_ea(w);
    assert_eq!(
        w.state(&["lane-gate", "ea", "--report", FAIL]).out,
        "retry\tea\t2\n"
    );
    let r = w.state(&["lane-gate", "ea", "--report", FAIL]);
    let id = r
        .out
        .strip_prefix("red\tea\t")
        .unwrap_or_else(|| panic!("{}", r.all()));
    id.trim().to_string()
}

#[test]
fn lane_gate_runs_after_the_merge_and_a_green_report_frees_lane_done() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    finish_lane_task(&w, "a-one", "a1.txt");
    finish_lane_task(&w, "a-two", "a2.txt");
    let r = w.state(&["lane-gate", "ea"]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (1, "radin-state: lane ea has not merged\n")
    );
    let from = w.git(&["rev-parse", "--short=12", "HEAD"]);
    let hash = queue_and_merge(&w, "ea");
    assert_eq!(w.state(&["lane-gate", "ea"]).out, "run\tea\t1\n");
    let r = w.state(&["lane-done", "ea"]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (1, "radin-state: lane ea gate is run\n")
    );
    let map = w.state(&["lane-gate", "ea", "--map"]).out;
    assert_eq!(
        map,
        format!(
            "{}\t{hash}\t{}\t{hash}\nfrom\t{from}\n",
            w.base(),
            w.p.display()
        )
    );
    let r = w.state(&[
        "lane-gate",
        "ea",
        "--report",
        "`STATUS: SUCCESS — checks green at abc`",
    ]);
    assert_eq!(r.out, "green\tea\n");
    assert_eq!(w.state(&["lane-gate", "ea"]).out, "green\tea\n");
    assert_eq!(w.state(&["lane-gate", "ea", "--report", FAIL]).code, 1);
    assert_eq!(w.state(&["lane-done", "ea"]).code, 0);
}

#[test]
fn two_failed_gates_file_a_priority_21_fix_with_the_lane_tasks_and_the_failures() {
    let w = W::new();
    let merge = merged_ea(&w);
    assert_eq!(
        w.state(&["lane-gate", "ea", "--report", FAIL]).out,
        "retry\tea\t2\n"
    );
    let map = w.state(&["lane-gate", "ea", "--map"]).out;
    assert!(
        map.ends_with("\nprevious\tSTATUS: FAILED — lint red\n"),
        "{map}"
    );
    let r = w.state(&[
        "lane-gate",
        "ea",
        "--report",
        "STATUS: INCONCLUSIVE — no cargo",
    ]);
    let id = format!("fix-red-{}-after-lane-ea", w.base());
    assert_eq!(r.out, format!("red\tea\t{id}\n"), "{}", r.all());
    let body = std::fs::read_to_string(w.task_file(&id)).unwrap();
    assert!(
        body.contains(&format!("merged into {} at {merge}", w.base())),
        "{body}"
    );
    assert!(body.contains("**Introduced by:** a-one, a-two\n"), "{body}");
    assert!(
        body.trim_end().ends_with(
            "- attempt 1: STATUS: FAILED — lint red\n- attempt 2: STATUS: INCONCLUSIVE — no cargo"
        ),
        "{body}"
    );
    let meta = w.bl(&["meta", &id], "").out;
    assert!(meta.contains("origin\ta-one"), "{meta}");
    let list = w.bl(&["list", "--order", "created"], "").out;
    let row = list.lines().find(|l| l.starts_with(&id)).unwrap();
    assert!(row.contains("maintenance"), "{row}");
    assert!(row.split('\x1f').any(|f| f == "21"), "{row:?}");
    let steps = w.state(&["steps-list"]).out;
    assert!(steps.contains(&format!("{id}\t0\tpending\t")), "{steps}");
    assert_eq!(w.read(&format!(".radin/state/hotfix/{id}")), "open\n");
    assert_eq!(
        w.state(&["lane-gate", "ea"]).out,
        format!("red\tea\t{id}\n")
    );
    assert_eq!(w.bl(&["list", "--order", "created"], "").out, list);
}

#[test]
fn a_gate_with_no_lane_task_in_the_merge_files_a_fix_without_origin() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    w.state(&["set-status", "a-one", "failed", "boom"]);
    w.state(&["set-status", "a-two", "failed", "boom"]);
    commit_in(&w, &lane_tree(&w, "a-one"), "x.txt", "x\n");
    queue_and_merge(&w, "ea");
    w.state(&["lane-gate", "ea", "--report", FAIL]);
    let r = w.state(&["lane-gate", "ea", "--report", FAIL]);
    let id = r.out.trim().rsplit('\t').next().unwrap().to_string();
    let body = std::fs::read_to_string(w.task_file(&id)).unwrap();
    assert!(
        body.contains("**Introduced by:** no lane task matched"),
        "{body}"
    );
    assert!(!w.bl(&["meta", &id], "").out.contains("origin"));
}

fn hotfix_merged(w: &W, id: &str) {
    let wt = format!("{}-hotfix-{id}", w.p.display());
    assert_eq!(w.prep_dir(id), wt);
    assert_eq!(
        w.git_at(Path::new(&wt), &["branch", "--show-current"]),
        format!("radin/hotfix-{id}")
    );
    finish_lane_task(w, id, "fix.txt");
    assert_eq!(queue_and_merge(w, &format!("hotfix-{id}")).len(), 12);
}

#[test]
fn an_open_hotfix_pauses_the_queue_takes_a_slot_and_closes_on_green() {
    let w = W::new();
    let id = red_ea(&w);
    assert_eq!(w.state(&["lane-merge"]).out, "waiting\tea\n");
    assert_eq!(
        w.state(&["lane-done", "ea"]).code,
        0,
        "a red lane may finish"
    );
    run_lane(&w, "eb");
    w.write(".radin/state/merge-queue", "eb\tqueued\n");
    let r = w.state(&["lane-merge"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (2, format!("paused\teb\t{id}\n").as_str())
    );
    let r = w.state(&["lane-next"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (0, format!("start\thotfix-{id}\n").as_str()),
        "{}",
        r.all()
    );
    finish_lane_task(&w, "b-one", "b1.txt");
    let wt = format!("{}-hotfix-{id}", w.p.display());
    assert_eq!(w.prep_dir(&id), wt);
    finish_lane_task(&w, &id, "fix.txt");
    let r = w.state(&["lane-queue", &format!("hotfix-{id}")]);
    assert_eq!(r.out, format!("queued\thotfix-{id}\t1\n"), "{}", r.all());
    assert_eq!(
        w.read(".radin/state/merge-queue"),
        format!("hotfix-{id}\tqueued\neb\tqueued\n")
    );
    let r = w.state(&["lane-merge"]);
    assert!(
        r.out.starts_with(&format!("merged\thotfix-{id}\t")),
        "{}",
        r.all()
    );
    let hot = format!("hotfix-{id}");
    assert_eq!(
        w.state(&["lane-gate", &hot, "--report", "STATUS: SUCCESS — ok"])
            .out,
        format!("green\t{hot}\n")
    );
    assert_eq!(w.read(&format!(".radin/state/hotfix/{id}")), "open\n");
    assert_eq!(w.state(&["lane-done", &hot]).code, 0);
    assert_eq!(w.read(&format!(".radin/state/hotfix/{id}")), "closed\n");
    let r = w.state(&["lane-merge"]);
    assert!(r.out.starts_with("merged\teb\t"), "{}", r.all());
}

#[test]
fn a_hotfix_lane_that_fails_twice_files_a_plain_fix_and_frees_the_queue() {
    let w = W::new();
    let id = red_ea(&w);
    w.state(&["lane-done", "ea"]);
    assert_eq!(w.state(&["lane-next"]).out, format!("start\thotfix-{id}\n"));
    hotfix_merged(&w, &id);
    let hot = format!("hotfix-{id}");
    assert_eq!(
        w.state(&["lane-gate", &hot, "--report", FAIL]).out,
        format!("retry\t{hot}\t2\n")
    );
    let r = w.state(&["lane-gate", &hot, "--report", FAIL]);
    let fix = r
        .out
        .strip_prefix(&format!("red\t{hot}\t"))
        .unwrap_or_else(|| panic!("{}", r.all()))
        .trim()
        .to_string();
    assert!(!w.exists(&format!(".radin/state/hotfix/{fix}")));
    assert_eq!(w.read(&format!(".radin/state/hotfix/{id}")), "closed\n");
    assert!(w
        .state(&["steps-list"])
        .out
        .contains(&format!("{fix}\t0\tpending\t")));
    assert_eq!(w.state(&["lane-done", &hot]).code, 0);
    run_lane(&w, "eb");
    finish_lane_task(&w, "b-one", "b1.txt");
    w.state(&["lane-queue", "eb"]);
    assert!(w.state(&["lane-merge"]).out.starts_with("merged\teb\t"));
}

#[test]
fn lanes_init_clears_gate_and_hotfix_files_and_rejects_a_hotfix_epic_while_main_prints_nothing() {
    let w = W::new();
    epics(&w);
    w.write(".radin/state/gate/ea", "green\n");
    w.write(".radin/state/hotfix/x", "open\n");
    assert_eq!(w.state(&["lanes-init"]).code, 0);
    assert!(!w.exists(".radin/state/gate/ea") && !w.exists(".radin/state/hotfix/x"));
    w.lane_mode("main");
    let r = w.state(&["lane-gate", "ea"]);
    assert_eq!((r.code, r.out.as_str()), (0, ""));
    assert_eq!(w.state(&["lane-gate"]).code, 1);
    w.bl(&["epic-add", "hotfix-z"], "");
    assert_eq!(
        w.bl(&["add", "fix", "z one", "--epic", "hotfix-z"], "body\n")
            .code,
        0
    );
    w.steps_init("a-one\t1\t\tpending\nz-one\t2\t\tpending\n");
    let r = w.state(&["lanes-init"]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (1, "radin-state: epic hotfix-z is reserved\n")
    );
}

fn wait_a_second() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

#[test]
fn lanes_recover_lands_unverified_work_with_its_lane() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    let wt = finish_lane_task(&w, "a-one", "a1.txt");
    let marker = w.git_at(&wt, &["rev-parse", "HEAD"]);
    w.prep_dir("a-two");
    std::fs::write(wt.join("w.txt"), "partial\n").unwrap();
    w.lane_mode("main");
    let r = w.state(&["lanes-recover"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.contains("parked\ta-two\tradin/ea\t"), "{}", r.out);
    assert!(r.out.ends_with("queued\tea\t1\n"), "{}", r.out);
    assert_eq!(w.read(".radin/state/lane-mode"), "lanes\n");
    assert_eq!(w.git_at(&wt, &["rev-parse", "HEAD~1"]), marker);
    assert_eq!(w.git_at(&wt, &["status", "--porcelain"]), "");
    assert_eq!(w.read(".radin/state/lanes/ea"), "running\n");
    let r = w.state(&["lane-merge"]);
    assert!(r.out.starts_with("merged\tea\t"), "{}", r.all());
    assert!(w.p.join("w.txt").exists());
    assert!(w.p.join("a1.txt").exists());
}

#[test]
fn lanes_recover_queue_orders_oldest_tip_first_and_drops_stale_rows_and_empty_lanes() {
    let w = W::new();
    epics(&w);
    assert_eq!(w.bl(&["epic-add", "ec"], "").code, 0);
    w.lane_mode("lanes");
    clean_root(&w);
    finish_lane_task(&w, "b-one", "b1.txt");
    wait_a_second();
    finish_lane_task(&w, "a-one", "a1.txt");
    w.git(&["branch", "radin/ec"]);
    w.write(".radin/state/merge-queue", "eb\theld\nzz\tqueued\n");
    w.write(".radin/state/lanes/ea", "done\n");
    let r = w.state(&["lanes-recover"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert_eq!(r.out, "dropped\tradin/ec\nqueued\teb\t1\nqueued\tea\t2\n");
    assert_eq!(
        w.read(".radin/state/merge-queue"),
        "eb\tqueued\nea\tqueued\n"
    );
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/ec"]));
    assert_eq!(w.read(".radin/state/lanes/eb"), "running\n");
    assert!(!w.exists(".radin/state/lanes/zz"));
}

#[test]
fn lanes_recover_routes_a_merged_row_and_repairs_its_missing_merge_record() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    merged(&w, "ea");
    let r = w.state(&["lanes-recover"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (0, "merged\tea\t-\n"),
        "{}",
        r.all()
    );
    assert_eq!(w.state(&["lane-done", "ea"]).code, 0);

    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    finish_lane_task(&w, "a-one", "a1.txt");
    finish_lane_task(&w, "a-two", "a2.txt");
    w.state(&["lane-queue", "ea"]);
    w.state(&["lane-merge"]);
    let record = w.read(".radin/state/gate/ea");
    assert!(record.starts_with("merge\t"), "{record}");
    w.write(".radin/state/gate/ea", "");
    let r = w.state(&["lanes-recover"]);
    assert_eq!(r.out, "merged\tea\t-\n", "{}", r.all());
    assert_eq!(
        w.read(".radin/state/gate/ea").lines().next(),
        record.lines().next()
    );

    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    run_lane(&w, "ea");
    finish_lane_task(&w, "a-one", "a1.txt");
    w.write(".radin/state/merge-queue", "ea\tmerged\n");
    let r = w.state(&["lanes-recover"]);
    assert_eq!(r.out, "queued\tea\t1\n", "{}", r.all());
    assert_eq!(w.read(".radin/state/merge-queue"), "ea\tqueued\n");
}

#[test]
fn lanes_recover_lands_a_dirty_lane_and_reconcile_lands_every_wip_branch() {
    let w = W::new();
    let r = w.state(&["lanes-recover"]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.all());
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    let wt = lane_tree(&w, "a-one");
    std::fs::remove_file(w.p.join(".radin/state/lane-base/a-one")).unwrap();
    std::fs::write(wt.join("d.txt"), "dirty\n").unwrap();
    for (b, f) in [("radin/wip/b-one", "b.txt"), ("radin/wip/gone", "g.txt")] {
        w.git(&["checkout", "-q", "-b", b]);
        w.commit_files(&[f]);
        w.git(&["checkout", "-q", "-"]);
    }
    w.write(".radin/state/hotfix/xx", "open\n");
    let r = w.state(&["lanes-recover"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.contains("committed\tradin/ea\t"), "{}", r.out);
    assert!(r.out.ends_with("queued\tea\t1\n"), "{}", r.out);
    assert!(!r.out.contains("wip"), "{}", r.out);
    assert_eq!(w.read(".radin/state/hotfix/xx"), "closed\n");
    assert_eq!(w.git_at(&wt, &["status", "--porcelain"]), "");
    let r = w.state(&["reconcile"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(w.p.join("b.txt").exists() && w.p.join("g.txt").exists());
    assert!(w
        .state(&["leftovers"])
        .out
        .lines()
        .all(|l| !l.contains("wip")));
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/wip/b-one"]));
    assert_eq!(
        w.state(&["steps-list"])
            .out
            .matches("b-one\t3\tpending")
            .count(),
        1
    );
    w.git(&["checkout", "-q", "-b", "radin/wip/clash"]);
    w.write("b.txt", "wip side\n");
    w.git(&["commit", "-qam", "wip side"]);
    w.git(&["checkout", "-q", "-"]);
    w.write("b.txt", "main side\n");
    w.git(&["commit", "-qam", "main side"]);
    let r = w.state(&["reconcile"]);
    assert_eq!(r.code, 3, "{}", r.all());
    assert!(r.out.contains("conflict\tradin/wip/clash\n"), "{}", r.out);
    assert_eq!(w.git(&["status", "--porcelain"]), "");
}

#[test]
fn lanes_recover_aborts_a_merge_left_in_a_lane_tree() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    w.state(&["lane-sync", "a-one"]);
    let wt = std::path::PathBuf::from(format!("{}-ea", w.p.display()));
    commit_in(&w, &wt, "c.txt", "lane\n");
    commit_in(&w, &w.p, "c.txt", "main\n");
    assert_eq!(w.state(&["lane-sync", "a-one"]).code, 3);
    let r = w.state(&["lanes-recover"]);
    assert_eq!(r.out, "queued\tea\t1\n", "{}", r.all());
    assert!(
        !common::git_in(&wt, &["rev-parse", "-q", "--verify", "MERGE_HEAD"])
            .status
            .success()
    );
    assert_eq!(w.git_at(&wt, &["status", "--porcelain"]), "");
}

#[test]
fn recover_keeps_a_lane_task_on_its_lane_and_lists_only_its_own_commits() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    let wt = finish_lane_task(&w, "a-one", "a1.txt");
    w.prep_dir("a-two");
    commit_in(&w, &wt, "a2.txt", "two\n");
    let r = w.state(&["recover", "a-two"]);
    assert_eq!(r.code, 3, "{}", r.all());
    assert_eq!(r.out.matches("branch_commit\t").count(), 1, "{}", r.out);
    let r = w.state(&["recover-reject", "a-two"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.starts_with("parked\ta-two\tradin/ea\t"), "{}", r.out);
    assert_eq!(w.git_at(&wt, &["status", "--porcelain"]), "");
    assert!(wt.join("a2.txt").exists());

    let eb = lane_tree(&w, "b-one");
    std::fs::write(eb.join("d.txt"), "dirty\n").unwrap();
    let r = w.state(&["recover", "b-one"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.starts_with("parked\tb-one\tradin/eb\t"), "{}", r.out);
    assert!(
        r.out.contains("recovered\tb-one\tparked on radin/eb"),
        "{}",
        r.out
    );
    assert_eq!(w.git_at(&eb, &["status", "--porcelain"]), "");
}

#[test]
fn prepare_resumes_a_parked_task_in_main_mode() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    let wt = lane_tree(&w, "a-one");
    legacy_wip(&w, &wt, "a-one");
    w.lane_mode("main");
    let r = w.state(&["prepare", "a-one"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert_eq!(std::fs::read_to_string(w.p.join("w.txt")).unwrap(), "wip\n");
    assert!(!w.git_ok(&["rev-parse", "--verify", "-q", "radin/wip/a-one"]));
}

#[test]
fn reconcile_skips_a_lane_branch_with_no_marker_and_no_lane_mode_file() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    clean_root(&w);
    finish_lane_task(&w, "a-one", "a1.txt");
    std::fs::remove_file(w.p.join(".radin/state/lane-mode")).unwrap();
    let r = w.state(&["reconcile"]);
    assert!(r.out.contains("skipped\tradin/ea\tlane\n"), "{}", r.all());
    assert!(w.git_ok(&["rev-parse", "--verify", "-q", "radin/ea"]));
}

#[test]
fn preflight_reports_leftovers_for_a_lone_wip_branch_a_queue_row_or_a_lane_base() {
    let w = W::new();
    epics(&w);
    assert!(!w.state(&["preflight"]).out.contains("leftovers"));
    w.git(&["branch", "radin/wip/a-one"]);
    assert!(w.state(&["preflight"]).out.contains("leftovers\n"));
    w.git(&["branch", "-D", "radin/wip/a-one"]);
    w.write(".radin/state/merge-queue", "ea\tqueued\n");
    assert!(w.state(&["preflight"]).out.contains("leftovers\n"));
    w.write(".radin/state/merge-queue", "");
    w.write(".radin/state/lane-base/a-one", "abc\n");
    assert!(w.state(&["preflight"]).out.contains("leftovers\n"));
}

#[test]
fn task_next_lane_picks_per_epic_refuses_a_waiting_lane_and_honors_teardown() {
    let w = W::new();
    epics(&w);
    w.state(&["lanes-init"]);
    let r = w.state(&["task-next", "--lane", "eb"]);
    assert_eq!(r.code, 1, "{}", r.all());
    assert!(r.err.contains("lane eb is not running"), "{}", r.err);
    w.state(&["lane-next"]);
    w.state(&["lane-next"]);
    let r = w.state(&["task-next", "--lane", "eb"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert!(r.out.starts_with("id\tb-one\n"), "{}", r.out);
    let r = w.state(&["task-next", "--lane", "ea"]);
    assert!(r.out.starts_with("id\ta-one\n"), "{}", r.out);
    assert_eq!(w.state(&["task-next", "--lane", "eb"]).code, 1);
    assert_eq!(w.state(&["task-next", "--lane"]).code, 1);
    w.state(&["teardown"]);
    assert_eq!(w.state(&["task-next", "--lane", "ea"]).code, 1);
}

#[test]
fn lanes_view_lists_running_lanes_with_task_sync_and_queue() {
    let w = W::new();
    epics(&w);
    assert_eq!(w.state(&["lanes-view"]).out, "");
    w.state(&["lanes-init"]);
    w.state(&["lane-next"]);
    assert_eq!(w.state(&["lanes-view"]).out, "lane\tea\t-\tnone\t-\n");
    w.state(&["set-status", "a-one", "in_progress"]);
    assert_eq!(w.state(&["lanes-view"]).out, "lane\tea\ta-one\tnone\t-\n");
    w.state(&["lane-next"]);
    w.write(".radin/state/merge-queue", "ea\tqueued\neb\tqueued\n");
    assert_eq!(
        w.state(&["lanes-view"]).out,
        "lane\tea\ta-one\tnone\t1\nlane\teb\t-\tnone\t2\n"
    );
    w.write(".radin/state/merge-queue", "ea\tmerged\n");
    assert_eq!(
        w.state(&["lanes-view"]).out.lines().next(),
        Some("lane\tea\ta-one\tnone\tmerged")
    );
}

#[test]
fn lanes_view_derives_sync_from_the_lane_worktree() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    w.write(".radin/state/lanes/ea", "running\n");
    let sync = || {
        w.state(&["lanes-view"])
            .out
            .split('\t')
            .nth(3)
            .unwrap()
            .to_string()
    };
    w.state(&["lane-sync", "a-one"]);
    assert_eq!(sync(), "current");
    commit_in(&w, &w.p, "m.txt", "main\n");
    assert_eq!(sync(), "behind");
    let wt = std::path::PathBuf::from(format!("{}-ea", w.p.display()));
    commit_in(&w, &wt, "c.txt", "lane\n");
    commit_in(&w, &w.p, "c.txt", "main\n");
    assert_eq!(w.state(&["lane-sync", "a-one"]).code, 3);
    assert_eq!(sync(), "conflict");
    std::fs::write(wt.join("c.txt"), "both\n").unwrap();
    w.git_at(&wt, &["add", "c.txt"]);
    assert_eq!(sync(), "merging");
}

#[test]
fn a_lane_map_prints_risk_high_after_a_high_risk_trailer_or_a_skip_but_not_a_suppression() {
    let w = W::new();
    merged_ea(&w);
    let j = ".radin/state/journal.jsonl";
    let add = |ev: &str, detail: &str| {
        let line = format!("{{\"ts\":\"2026-01-01T00:00:00Z\",\"event\":\"{ev}\",\"id\":\"a-two\",\"detail\":\"{detail}\"}}\n");
        w.write(j, &format!("{}{line}", w.read(j)));
        w.state(&["lane-gate", "ea", "--map"]).out
    };
    assert!(!add("weakened", "src/a.rs (suppression added)").contains("risk"));
    assert!(add("weakened", "tests/a.rs (skip added)").ends_with("\nrisk\thigh\n"));
    let kept: String = w
        .read(j)
        .lines()
        .filter(|l| !l.contains("weakened"))
        .map(|l| format!("{l}\n"))
        .collect();
    w.write(j, &kept);
    assert!(add("risk", "high").ends_with("\nrisk\thigh\n"));
}

#[test]
fn an_owed_dependency_frees_its_dependent_on_the_same_lane() {
    let w = W::new();
    epics(&w);
    w.lane_mode("lanes");
    let wt = lane_tree(&w, "a-one");
    let r = w.state(&["dep-owed", "a-one", "device run"]);
    assert_eq!(r.code, 3, "{}", r.all());
    let work = commit_in(&w, &wt, "one.txt", "1\n");
    w.state(&["task-report", "a-one", "STATUS: INCONCLUSIVE — no device"]);
    let r = w.state(&["dep-owed", "a-one", "device run"]);
    assert_eq!(r.code, 0, "{}", r.all());
    assert_eq!(w.state(&["deps-check", "a-two"]).code, 0);
    let wt = lane_tree(&w, "a-two");
    assert_eq!(std::fs::read_to_string(wt.join("one.txt")).unwrap(), "1\n");
    assert!(w.git_ok(&["merge-base", "--is-ancestor", &work, "radin/ea"]));
}
