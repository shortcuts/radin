mod common;
use common::{git_in, W};

#[test]
fn task_done_exits_3_for_a_commit_that_changes_a_file_under_radin() {
    let w = W::new();
    w.write(".radin/state/leak", "x\n");
    w.git(&["add", "-f", ".radin/state/leak"]);
    w.git(&["commit", "-q", "-m", "leak"]);
    let r = w.state(&["task-done", "t-one", "HEAD"]);
    assert_eq!(r.code, 3);
    assert!(r.all().contains(".radin/"), "{}", r.all());
}

#[test]
fn task_report_accepts_a_commit_inside_the_plan_paths() {
    let w = W::new();
    w.plan_with(&["lib/a.sh"]);
    w.commit_files(&["lib/a.sh"]);
    let r = w.report_success();
    assert_eq!(r.code, 0);
    assert!(
        r.all()
            .contains(&format!("recorded at {}", w.hash.borrow())),
        "{}",
        r.all()
    );
    assert!(w.tele.borrow().is_empty());
}

#[test]
fn task_report_accepts_a_commit_outside_the_plan_or_editing_agents_md_and_records_nothing() {
    let w = W::new();
    w.plan_with(&["lib/a.sh"]);
    w.commit_files(&["lib/a.sh", "lib/other.sh", "AGENTS.md"]);
    let r = w.report_success();
    assert_eq!(r.code, 0);
    assert!(
        r.out.contains(&format!("recorded at {}", w.hash.borrow())),
        "{}",
        r.out
    );
    assert!(w.tele.borrow().is_empty(), "{:?}", w.tele.borrow());
}

#[test]
fn a_commit_touching_radin_still_exits_through_task_dones_message() {
    let w = W::new();
    w.plan_with(&["lib/a.sh"]);
    git_in(&w.p, &["add", ".gitignore"]);
    git_in(&w.p, &["commit", "-q", "-m", "ignore"]);
    w.write(".radin/state/leak", "x\n");
    w.git(&["add", "-f", ".radin/state/leak"]);
    w.git(&["commit", "-q", "-m", "leak"]);
    *w.hash.borrow_mut() = w.git(&["rev-parse", "--short=12", "HEAD"]);
    let out = w.report_failed().out;
    assert!(out.contains("changes a file under .radin/"), "{out}");
    assert!(!out.contains("outside its plan paths"), "{out}");
}

#[test]
fn a_task_with_no_plan_paths_passes() {
    let w = W::new();
    w.commit_files(&["lib/any.sh"]);
    w.steps_init("t-one\t1\t\tpending\n");
    assert!(w.report_success().out.contains("recorded at"));
    assert!(w.tele.borrow().is_empty());
}

#[test]
fn a_failing_telemetry_call_does_not_block_a_commit_with_an_extra_file() {
    let w = W::new();
    w.tele_fail.set(true);
    w.plan_with(&["lib/a.sh"]);
    w.commit_files(&["lib/other.sh"]);
    assert!(w.report_success().out.contains("recorded at"));
    assert!(w.tele.borrow().is_empty());
}

#[test]
fn task_fact_keeps_the_evidence_token_and_records_the_long_form_path() {
    let w = W::new();
    let r = w.state(&[
        "task-fact",
        "t-one",
        "STATUS: FOUND — [measured] lib/x.sh sets A=1; long form: /p/state/facts/t-one.md",
    ]);
    assert_eq!(r.out, "task-fact: recorded on t-one\n");
    let task = std::fs::read_to_string(w.task_file("t-one")).unwrap();
    assert!(
        task.contains("**Fact:** [measured] lib/x.sh sets A=1"),
        "{task}"
    );
    assert!(!task.contains("long form"), "{task}");
    assert!(w
        .bl(&["meta", "t-one"], "")
        .out
        .contains("facts\t/p/state/facts/t-one.md"));
}

#[test]
fn task_fact_labels_a_tokenless_answer_a_guess_and_not_found_exits_non_zero() {
    let w = W::new();
    w.state(&["task-fact", "t-one", "STATUS: FOUND — no token here"]);
    assert!(std::fs::read_to_string(w.task_file("t-one"))
        .unwrap()
        .contains("**Fact:** [guess] no token here"));
    assert_ne!(
        w.state(&["task-fact", "t-one", "STATUS: NOT FOUND — looked"])
            .code,
        0
    );
}

#[test]
fn task_diagnosis_records_a_root_cause_from_the_diagnosed_line_not_diagnosed_exits_non_zero() {
    let w = W::new();
    w.state(&[
        "task-diagnosis",
        "t-one",
        "STATUS: DIAGNOSED — [inferred] off by one in f; no siblings",
    ]);
    assert!(std::fs::read_to_string(w.task_file("t-one"))
        .unwrap()
        .contains("**Root cause:** [inferred] off by one in f; no siblings"));
    assert_ne!(
        w.state(&["task-diagnosis", "t-one", "STATUS: NOT DIAGNOSED — nothing"])
            .code,
        0
    );
}

#[test]
fn steps_waiting_prints_id_note_for_each_deferred_entry_and_skips_max_attempts_blocks() {
    let w = W::new();
    w.write(
        ".radin/state/BACKLOG_STEPS.json",
        "{\"id\":\"t-one\",\"order\":1,\"status\":\"blocked\",\"reason\":\"deferred\",\"depends_on\":[],\"attempts\":1,\"debugged\":0,\"note\":\"which db?\"}\n{\"id\":\"t-two\",\"order\":2,\"status\":\"blocked\",\"reason\":\"max-attempts\",\"depends_on\":[],\"attempts\":3,\"debugged\":0,\"note\":\"crashed\"}\n",
    );
    let r = w.state(&["steps-waiting"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (0, "t-one\tdeferred\twhich db?\n")
    );
}

#[test]
fn stop_check_lists_blocked_tasks_and_exits_0_only_when_none_can_run() {
    let w = W::new();
    let blocked = "{\"id\":\"t-one\",\"order\":1,\"status\":\"blocked\",\"reason\":\"deferred\",\"depends_on\":[],\"attempts\":1,\"debugged\":0,\"note\":\"which db?\"}\n";
    w.write(".radin/state/BACKLOG_STEPS.json", blocked);
    let r = w.state(&["stop-check"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (0, "t-one\tdeferred\twhich db?\n")
    );
    w.write(
        ".radin/state/BACKLOG_STEPS.json",
        &format!("{blocked}{{\"id\":\"t-two\",\"order\":2,\"status\":\"in_progress\",\"depends_on\":[],\"attempts\":1,\"debugged\":0,\"note\":\"\"}}\n"),
    );
    let r = w.state(&["stop-check"]);
    assert_eq!((r.code, r.out.as_str()), (1, ""));
}

#[test]
fn preflight_prints_one_tagged_line_per_applicable_branch_and_only_empty_on_an_empty_backlog() {
    let w = W::new();
    w.write(
        ".radin/state/BACKLOG_STEPS.json",
        "{\"id\":\"t-one\",\"order\":1,\"status\":\"blocked\",\"reason\":\"deferred\",\"depends_on\":[],\"attempts\":1,\"debugged\":0,\"note\":\"which db?\"}\n{\"id\":\"t-two\",\"order\":2,\"status\":\"in_progress\",\"depends_on\":[],\"attempts\":2,\"debugged\":0,\"note\":\"dispatched\"}\n",
    );
    w.bl(&["epic-move", "t-one", "--none"], "");
    let r = w.state(&["preflight"]);
    assert_eq!(r.code, 0);
    for line in [
        "stuck\tt-two\t2\tdispatched",
        "waiting\tt-one\tdeferred\twhich db?",
        "loose\tt-one",
        "rank\tt-one",
    ] {
        assert!(r.out.contains(line), "{line} in {}", r.out);
    }
    assert!(!r.out.contains("session\t"), "{}", r.out);
    w.bl(&["epic-add", "e"], "ctx");
    w.bl(&["epic-move", "t-one", "e"], "");
    let r = w.state(&["preflight"]);
    assert!(!r.out.contains("loose\t"), "{}", r.out);
    w.bl(&["remove", "t-one"], "");
    let r = w.state(&["preflight"]);
    assert_eq!((r.code, r.out.as_str()), (0, "empty\n"));
}

#[test]
fn resume_moves_failed_and_retryable_blocked_entries_to_pending_and_keeps_waiting_and_max_attempts_blocks(
) {
    let w = W::new();
    w.write(
        ".radin/state/BACKLOG_STEPS.json",
        "{\"id\":\"t-one\",\"order\":1,\"status\":\"failed\",\"depends_on\":[],\"attempts\":2,\"debugged\":1,\"note\":\"tests red\"}\n\
         {\"id\":\"t-two\",\"order\":2,\"status\":\"blocked\",\"reason\":\"rejected\",\"depends_on\":[],\"attempts\":1,\"debugged\":0,\"note\":\"crashed\"}\n\
         {\"id\":\"t-three\",\"order\":3,\"status\":\"blocked\",\"reason\":\"deferred\",\"depends_on\":[],\"attempts\":1,\"debugged\":0,\"note\":\"which db?\"}\n\
         {\"id\":\"t-four\",\"order\":4,\"status\":\"blocked\",\"reason\":\"max-attempts\",\"depends_on\":[],\"attempts\":3,\"debugged\":0,\"note\":\"dispatched 3 times without finishing (MAX_ATTEMPTS) -- needs a human look\"}\n\
         {\"id\":\"t-five\",\"order\":5,\"status\":\"blocked\",\"reason\":\"dependency\",\"depends_on\":[],\"attempts\":0,\"debugged\":0,\"note\":\"task 't-five' waiting on dependency 't-x', which is pending\"}\n\
         {\"id\":\"t-six\",\"order\":6,\"status\":\"blocked\",\"reason\":\"unmerged\",\"depends_on\":[],\"attempts\":1,\"debugged\":0,\"note\":\"done on radin/t-six\"}\n",
    );
    let r = w.state(&["resume"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (0, "t-one\tfailed\nt-two\tblocked\nt-six\tblocked\n")
    );
    let list = w.state(&["steps-list"]).out;
    for row in [
        "t-one\t1\tpending\t2\t\n",
        "t-two\t2\tpending\t1\t\n",
        "t-three\t3\tblocked\t1\twhich db?\n",
        "t-five\t5\tblocked\t0\t",
        "t-six\t6\tpending\t1\t",
        "t-four\t4\tblocked\t3\t",
    ] {
        assert!(list.contains(row), "{row:?} in {list:?}");
    }
    assert!(
        w.read(".radin/state/BACKLOG_STEPS.json")
            .contains("\"debugged\":1"),
        "debugged flag kept"
    );
}

#[test]
fn an_unknown_state_command_lists_every_subcommand_in_its_usage_line_steps_open_included() {
    let w = W::new();
    let r = w.state(&["no-such-command"]);
    assert_ne!(r.code, 0);
    assert!(
        r.err
            .starts_with("radin-state: unknown command: no-such-command (teardown|steps-init|"),
        "{}",
        r.err
    );
    for name in [
        "steps-open",
        "steps-list",
        "steps-waiting",
        "answered",
        "retry",
    ] {
        assert!(r.err.contains(name), "{name}");
    }
    assert!(w.state(&[]).err.contains("unknown command: <none> ("));
    let r = w.state(&["wave"]);
    assert_ne!(r.code, 0);
    assert!(r.err.contains("unknown command: wave ("), "{}", r.err);
    assert!(!r.err.contains("wave-partition"), "{}", r.err);
}

#[test]
fn steps_init_removes_the_legacy_state_dirs_and_keeps_lane_markers() {
    let w = W::new();
    let legacy = [
        "unmerged/x",
        "stacked/x",
        "prepared/x.json",
        "wave-of/x",
        "groups/x",
        "partition",
    ];
    let kept = ["lane-base/x", "lanes/e"];
    for f in legacy.iter().chain(&kept) {
        w.write(&format!(".radin/state/{f}"), "x\n");
    }
    w.steps_init("t-one\t1\t\tpending\n");
    for f in legacy {
        assert!(!w.exists(&format!(".radin/state/{f}")), "{f}");
    }
    for f in kept {
        assert!(w.exists(&format!(".radin/state/{f}")), "{f}");
    }
}

#[test]
fn reconcile_lands_every_leftover_branch_but_a_live_one_and_files_a_follow_up_for_unfinished_work()
{
    let w = W::new();
    let base = w.base();
    w.bl(&["add", "fix", "t two", "--deps", "t-one"], "body\n");
    w.bl(&["add", "fix", "t three"], "body\n");
    w.steps_init("t-one\t1\t\tpending\nt-two\t2\tt-one\tpending\nt-three\t3\t\tpending\n");
    w.state(&["set-status", "t-one", "failed", "tests red"]);
    w.state(&["set-status", "t-three", "in_progress", ""]);
    for b in ["t-one", "t-three", "b", "c"] {
        w.git(&["checkout", "-q", "-b", &format!("radin/{b}"), &base]);
        w.write(&format!("{b}.txt"), &format!("{b}\n"));
        w.git(&["add", &format!("{b}.txt")]);
        w.git(&["commit", "-q", "-m", &format!("feat: {b}")]);
    }
    w.git(&["checkout", "-q", &base]);
    w.git(&["branch", "radin/e"]);
    let (wc, we) = (w.work.join("proj-c"), w.work.join("proj-e"));
    w.git(&["worktree", "add", "-q", wc.to_str().unwrap(), "radin/c"]);
    w.git(&["worktree", "add", "-q", we.to_str().unwrap(), "radin/e"]);
    std::fs::write(wc.join("dirt.txt"), "dirt\n").unwrap();
    assert!(w.state(&["preflight"]).out.contains("leftovers"));
    let r = w.state(&["reconcile"]);
    assert_eq!(r.code, 0, "{}", r.all());
    for line in [
        "merged\tradin/t-one\t",
        "merged\tradin/b\t",
        "merged\tradin/c\t",
        "skipped\tradin/t-three\tin progress",
        "removed\tradin/e",
    ] {
        assert!(r.out.contains(line), "{line} in {}", r.out);
    }
    for b in ["t-one", "b", "c", "e"] {
        assert!(
            w.git(&["branch", "--list", &format!("radin/{b}")])
                .is_empty(),
            "{b}"
        );
    }
    assert!(!w.git(&["branch", "--list", "radin/t-three"]).is_empty());
    assert!(!wc.exists() && !we.exists());
    assert!(w.exists("t-one.txt") && w.exists("dirt.txt"));
    assert!(w
        .state(&["completed-list"])
        .out
        .lines()
        .any(|l| l.starts_with("t-one\t")));
    let fu = w
        .bl(&["find", "Finish: t one"], "")
        .out
        .split('\t')
        .next()
        .unwrap()
        .to_string();
    assert!(!fu.is_empty());
    let task = std::fs::read_to_string(w.task_file(&fu)).unwrap();
    assert!(
        task.contains("t-one") && task.contains("tests red"),
        "{task}"
    );
    let two = w.bl(&["find", "t-two"], "").out;
    assert_eq!(two.lines().next().unwrap().split('\t').nth(5).unwrap(), fu);
    assert!(!w.state(&["reconcile"]).out.contains("merged"));
    assert!(w.bl(&["meta", &fu], "").out.contains("origin\tt-one\n"));
    let j = w.read(".radin/state/journal.jsonl");
    for ev in [
        "\"event\":\"marker-set\",\"id\":\"t-one\",\"detail\":\"landing/t-one ",
        "\"event\":\"marker-set\",\"id\":\"t-one\",\"detail\":\"landing/t-one.follow-up ",
        "\"event\":\"marker-clear\",\"id\":\"t-one\",\"detail\":\"landing/t-one\"",
        "\"event\":\"marker-clear\",\"id\":\"t-one\",\"detail\":\"landing/t-one.follow-up\"",
        "\"event\":\"reconcile-skipped\",\"id\":\"t-three\",\"detail\":\"in progress\"",
    ] {
        assert!(j.contains(ev), "{ev} in {j}");
    }
}

fn commit_with_trailer(w: &W, files: &[&str], trailer: &str) {
    git_in(&w.p, &["add", ".gitignore"]);
    git_in(&w.p, &["commit", "-q", "-m", "ignore"]);
    for f in files {
        w.write(f, "x\n");
    }
    let mut add = vec!["add", "--"];
    add.extend(files);
    w.git(&add);
    w.git(&["commit", "-q", "-m", "c", "--trailer", trailer]);
    *w.hash.borrow_mut() = w.git(&["rev-parse", "--short=12", "HEAD"]);
}

const JOURNAL: &str = ".radin/state/journal.jsonl";

#[test]
fn task_report_judges_every_commit_of_a_lane_task_not_only_the_reported_one() {
    let w = W::new();
    w.plan_with(&["lib/a.sh"]);
    w.write(
        ".radin/state/lane-base/t-one",
        &w.git(&["rev-parse", "HEAD"]),
    );
    w.commit_files(&["lib/a.sh", "Makefile"]);
    w.write("lib/a.sh", "# shellcheck disable=SC2086\n");
    w.git(&["commit", "-qam", "c", "--amend"]);
    w.commit_files(&["lib/b.sh"]);
    assert_eq!(w.report_success().code, 0);
    let j = w.read(JOURNAL);
    assert!(j.contains("lib/a.sh (suppression added)"), "{j}");
    assert!(j.contains("\"event\":\"verify-edit\""), "{j}");
}

#[test]
fn task_report_journals_a_verification_file_edit_a_weakened_check_and_a_commit_with_no_trailer() {
    let w = W::new();
    w.plan_with(&["lib/a.sh"]);
    w.commit_files(&["lib/a.sh", "Makefile"]);
    w.write("lib/a.sh", "# shellcheck disable=SC2086\n");
    w.git(&["commit", "-qam", "c", "--amend"]);
    *w.hash.borrow_mut() = w.git(&["rev-parse", "--short=12", "HEAD"]);
    assert_eq!(w.report_success().code, 0);
    let j = w.read(JOURNAL);
    assert!(
        j.contains(
            "\"event\":\"weakened\",\"id\":\"t-one\",\"detail\":\"lib/a.sh (suppression added)\""
        ),
        "{j}"
    );
    let fixture = w.read(".radin/state/fixtures/t-one.json");
    let h = w.hash.borrow().clone();
    assert!(
        fixture.contains(&format!("\"commit\":\"{h}\"")) && fixture.contains("\"category\":"),
        "{fixture}"
    );
    assert!(w
        .state(&["report"])
        .out
        .contains("Checks weakened (tests or asserts removed, skips or lint suppressions added):\n- t-one — lib/a.sh (suppression added)"));
    assert!(
        j.contains("\"event\":\"verify-edit\"") && j.contains("Makefile"),
        "{j}"
    );
    assert!(j.contains("\"event\":\"unstamped\""), "{j}");
    assert!(w
        .tele
        .borrow()
        .iter()
        .any(|t| t.starts_with("verify-edit ")));
}

#[test]
fn a_verification_file_the_plan_lists_is_no_edit_and_a_high_risk_trailer_is_journaled() {
    let w = W::new();
    w.plan_with(&["Makefile"]);
    commit_with_trailer(
        &w,
        &["Makefile"],
        "Verified: test=pass, lint=pass, risk=high",
    );
    assert_eq!(w.report_success().code, 0);
    let j = w.read(JOURNAL);
    assert!(
        !j.contains("verify-edit") && !j.contains("unstamped"),
        "{j}"
    );
    assert!(
        j.contains("\"event\":\"risk\"") && j.contains("\"detail\":\"high\""),
        "{j}"
    );
}

#[test]
fn pattern_seen_counts_per_slug_files_one_check_entry_and_rejects_a_bad_slug() {
    let w = W::new();
    let check = "Add a check that fails on the missing-await pattern";
    let filed = |w: &W| w.bl(&["list"], "").out.matches(check).count();
    assert_eq!(w.state(&["pattern-seen", "missing-await"]).out, "1\n");
    assert_eq!(w.state(&["pattern-seen", "other"]).out, "1\n");
    assert_eq!(filed(&w), 0);
    assert_eq!(w.state(&["pattern-seen", "missing-await"]).out, "2\n");
    assert_eq!(filed(&w), 1);
    assert_eq!(w.state(&["pattern-seen", "missing-await"]).out, "3\n");
    assert_eq!(filed(&w), 1);
    assert_eq!(w.state(&["pattern-seen", "Bad Slug"]).code, 1);
}
