#[path = "common/cli.rs"]
mod cli;
mod common;

use cli::{git, radin_with, stub};
use std::fs;

#[test]
fn eval_run_replays_a_fixture_per_side_and_scores_pass_k_only_with_yes() {
    let t = tempfile::tempdir().unwrap();
    let (home, repo, bin) = (t.path().join("h"), t.path().join("r"), t.path().join("bin"));
    for d in [&home, &repo, &bin] {
        fs::create_dir_all(d).unwrap();
    }
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(repo.join(".gitignore"), ".radin/\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "base"]);
    fs::write(repo.join("a.txt"), "done\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "task"]);
    let commit = git(&repo, &["rev-parse", "--short=12", "HEAD"]);
    fs::create_dir_all(repo.join(".radin/state/fixtures")).unwrap();
    fs::write(
        repo.join(".radin/state/fixtures/t.json"),
        format!(
            r#"{{"id":"t","commit":"{}","category":"fix","title":"Make a","body":"Write a.txt.","acceptance":["a.txt exists"],"complexity":""}}"#,
            commit.trim()
        ),
    )
    .unwrap();
    stub(
        &bin,
        "claude",
        "echo \"$@\" >> \"$HOME/claude.args\"\n\
         if grep -q EVAL-MARK; then echo '{\"result\":\"STATUS: SUCCESS — abc\",\"total_cost_usd\":0.5}';\n\
         else echo '{\"result\":\"STATUS: FAILED — no\",\"total_cost_usd\":0.25}'; fi\n",
    );
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let env = [("PATH", path.as_str())];
    let run = |a: &[&str]| radin_with(&repo, &home, a, "", &env);
    let (base, cand) = (t.path().join("base"), t.path().join("cand"));
    for h in [&base, &cand] {
        assert_eq!(run(&["eval", "render", h.to_str().unwrap()]).code, 0);
    }
    let exe = cand.join(".radin/hosts/claude/lib/radin-prompt-execution.md");
    let text = fs::read_to_string(&exe).unwrap();
    fs::write(
        &exe,
        text.replacen(
            "Execute the task below.",
            "Execute the task below. EVAL-MARK",
            1,
        ),
    )
    .unwrap();
    let args = [
        "eval",
        "run",
        "--baseline",
        base.to_str().unwrap(),
        "--candidate",
        cand.to_str().unwrap(),
        "-k",
        "2",
        "--check",
        "true",
    ];
    let plan = run(&args);
    assert!(
        plan.out
            .contains("1 fixtures x 2 sides x k=2 = 4 claude -p runs"),
        "{}",
        plan.out
    );
    assert!(!home.join("claude.args").exists());
    let mut yes = args.to_vec();
    yes.push("--yes");
    let r = run(&yes);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(
        r.out,
        "fixture\tbaseline\tcandidate\nt\t0/2 $0.50\t2/2 $1.00\npass^2: baseline 0/1 $0.50, candidate 1/1 $1.00\n",
        "{}",
        r.err
    );
    let calls = fs::read_to_string(home.join("claude.args")).unwrap();
    assert_eq!(calls.lines().count(), 4);
    assert!(calls.contains("--permission-mode auto --model "), "{calls}");
    assert_eq!(git(&repo, &["worktree", "list"]).lines().count(), 1);
}
