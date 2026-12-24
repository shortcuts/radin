#[path = "tui_pty/harness.rs"]
#[allow(dead_code)]
mod harness;
#[path = "common/stubs.rs"]
mod stubs;

use harness::Term;
use regex::Regex;
use stubs::Sandbox;

fn term(s: &Sandbox, args: &[&str]) -> Term {
    let path = format!("{}:/usr/bin:/bin", s.bin.display());
    let (log, bin) = (s.home.display().to_string(), s.bin.display().to_string());
    let mut all = vec!["install", "--dry-run"];
    all.extend(args);
    Term::spawn_args(
        &s.work,
        (100, 40),
        &[
            ("PATH", &path),
            ("MOCK_LOG_DIR", &log),
            ("MOCK_BIN", &bin),
            ("RADIN_DETAILS", "1"),
        ],
        &all,
    )
}

// The question each step asks. Keys sent before a step reads them can land while the terminal is out of raw mode.
const HOSTS: &str = "Install radin for";
const MODELS: &str = "radin picks between them per task";
const LANES: &str = "epics that radin-batch works at the same time";
const PKG: &str = "installs rtk and fff-mcp";

fn screen_text(t: &mut Term) -> String {
    let esc = Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").unwrap();
    esc.replace_all(&t.raw(), "").replace('\r', "")
}

fn codex_box() -> Sandbox {
    let s = Sandbox::new();
    s.add("codex");
    s
}

#[test]
fn the_wizard_walks_hosts_models_lanes_and_package_manager_keeps_every_answer_and_installs() {
    let s = codex_box();
    let mut t = term(&s, &[]);
    t.wait_for(HOSTS);
    t.keys("\r", MODELS);
    t.keys("\r", LANES);
    t.keys("\r", PKG);
    t.send("\r");
    assert_eq!(t.exit_code(), 0);
    let o = screen_text(&mut t);
    for want in [
        "❯ ◼ Claude Code",
        "◼ Codex CLI",
        "│\n◇  Hosts\n│  Claude Code, Codex CLI\n",
        "│\n◇  Sub-agent models\n│  sonnet, haiku for small tasks\n",
        "│\n◇  Parallel lanes\n│  2 at once\n",
        "│\n◇  Package manager\n│  brew\n",
        "◇  Dry run, nothing changed",
    ] {
        assert!(o.contains(want), "{want}\n{o}");
    }
}

#[test]
fn left_returns_to_the_previous_step_and_keeps_its_answer() {
    let s = codex_box();
    let mut t = term(&s, &[]);
    t.wait_for(HOSTS);
    t.keys("j \r", MODELS);
    t.keys("\x1b[D", HOSTS);
    t.keys("\r", MODELS);
    t.keys("\r", LANES);
    t.keys("\r", PKG);
    t.send("\r");
    assert_eq!(t.exit_code(), 0);
    let o = screen_text(&mut t);
    assert!(o.contains("◇  Hosts\n│  Claude Code\n"), "{o}");
}

#[test]
fn unticking_every_host_is_refused_and_the_list_stays() {
    let s = codex_box();
    let mut t = term(&s, &[]);
    t.wait_for(HOSTS);
    t.keys("a\r", "pick at least one host");
    t.keys("a\r", MODELS);
    t.keys("\r", LANES);
    t.keys("\r", PKG);
    t.send("\r");
    assert_eq!(t.exit_code(), 0);
    let o = screen_text(&mut t);
    assert!(
        o.contains("pick at least one host") && o.contains("◇  Hosts\n│  Claude Code, Codex CLI\n"),
        "{o}"
    );
}

#[test]
fn arrow_keys_move_the_selection_and_enter_confirms_it() {
    let s = Sandbox::new();
    let mut t = term(&s, &["--only", "claude"]);
    t.wait_for(MODELS);
    t.keys("\x1b[B\r", "Strongest model");
    t.keys("\x1b[B\r", "Cheapest model");
    t.keys("\r", LANES);
    t.keys("\x1b[A\r", PKG);
    t.send("\r");
    assert_eq!(t.exit_code(), 0);
    let o = screen_text(&mut t);
    for want in [
        "◇  Sub-agent models\n│  haiku, haiku for small tasks\n",
        "◇  Parallel lanes\n│  off\n",
    ] {
        assert!(o.contains(want), "{want}\n{o}");
    }
}

#[test]
fn ctrl_c_in_the_picker_aborts_with_status_130_and_installs_nothing() {
    let s = Sandbox::new();
    let mut t = term(&s, &["--only", "claude"]);
    t.wait_for(MODELS);
    t.send("\x03");
    assert_eq!(t.exit_code(), 130);
    let o = screen_text(&mut t);
    assert!(o.contains("aborted."), "{o}");
    assert!(!o.contains("partial install"));
    assert!(s.tree().is_empty());
}

/// A real install on a terminal of `size`, with `env` for the stubs.
fn live(s: &Sandbox, size: (u16, u16), env: &[(&str, &str)]) -> Term {
    let path = format!("{}:/usr/bin:/bin", s.bin.display());
    let (log, bin) = (s.home.display().to_string(), s.bin.display().to_string());
    let mut all = vec![
        ("PATH", path.as_str()),
        ("MOCK_LOG_DIR", &log),
        ("MOCK_BIN", &bin),
    ];
    all.extend(env);
    Term::spawn_args(&s.work, size, &all, &["install", "--yes"])
}

#[test]
fn a_live_install_redraws_in_place_and_explains_a_failed_companion_after_the_step() {
    let s = Sandbox::new();
    let mut t = live(
        &s,
        (60, 60),
        &[("MOCK_FAIL", "brew"), ("RADIN_DETAILS", "")],
    );
    assert_eq!(t.exit_code(), 0);
    assert!(t.raw().contains('⠋'), "no spinner");
    let o = t.screen();
    let at = |w: &str| o.find(w).unwrap_or_else(|| panic!("{w}\n{o}"));
    assert!(at("◇  radin installed") < at("◇  Companion tools"), "{o}");
    assert!(
        at("◇  Companion tools") < at("▲  rtk did not install"),
        "{o}"
    );
    assert!(
        at("Retry with radin update") < at("◇  radin is ready"),
        "{o}"
    );
    assert!(
        !o.contains('⠋') && o.matches("Companion tools").count() == 1,
        "{o}"
    );
    assert!(
        o.lines().all(|l| l.starts_with(['┌', '│', '◇', '▲', '└'])),
        "{o}"
    );
}
