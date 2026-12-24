use crate::{jsonedit, Ctx, Out};
use std::fs;

fn settings_file(c: &Ctx) -> String {
    let p = c.home.join(".claude/settings.json");
    p.to_string_lossy().into_owned()
}

/// Both spellings, since Claude Code matches a Read rule against the path it is asked to read.
fn allow_rules(c: &Ctx) -> Vec<String> {
    let home = c.home.join(".radin");
    let real = if home.is_dir() {
        fs::canonicalize(&home).unwrap_or_else(|_| home.clone())
    } else {
        home.clone()
    };
    let mut v = vec![format!("Read(/{}/**)", home.display())];
    if real != home {
        v.push(format!("Read(/{}/**)", real.display()));
    }
    v
}

fn legacy_allow_rules(c: &Ctx) -> Vec<String> {
    let claude = c.home.join(".claude");
    let real = fs::canonicalize(&claude).unwrap_or_else(|_| claude.clone());
    let mut v = vec![format!("Read(/{}/.radin/**)", claude.display())];
    if real != claude {
        v.push(format!("Read(/{}/.radin/**)", real.display()));
    }
    v
}

fn edit(c: &Ctx, add: bool, rules: &[String]) -> Out {
    let refs: Vec<&str> = rules.iter().map(String::as_str).collect();
    jsonedit::edit_allow(&settings_file(c), add, &refs)
}

/// Any home's radin `Read` rule: a shared settings file holds one per machine, and each must appear once.
fn is_radin_rule(rule: &str) -> bool {
    rule.starts_with("Read(/") && rule.ends_with("/.radin/**)")
}

pub fn allow(c: &Ctx) -> Out {
    let rules = allow_rules(c);
    let refs: Vec<&str> = rules.iter().map(String::as_str).collect();
    jsonedit::edit_allow_once(&settings_file(c), true, &refs, &is_radin_rule)
}

pub fn unallow(c: &Ctx) -> Out {
    edit(c, false, &[allow_rules(c), legacy_allow_rules(c)].concat())
}

pub fn unallow_legacy(c: &Ctx) -> Out {
    edit(c, false, &legacy_allow_rules(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Host;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    fn with_home<T>(f: impl FnOnce(&Ctx, &Path) -> T) -> T {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().canonicalize().unwrap();
        fs::create_dir_all(home.join(".claude")).unwrap();
        let env = |_: &str| None;
        let cli = |_: &Path, _: &[&str], _: &str| -> Out { panic!("nested call") };
        let c = Ctx {
            cwd: home.clone(),
            home: home.clone(),
            host: Host::Claude,
            stdin: String::new(),
            env: &env,
            cli: &cli,
        };
        f(&c, &home)
    }

    fn settings(h: &Path) -> PathBuf {
        h.join(".claude/settings.json")
    }

    #[test]
    fn allow_adds_once_keeps_foreign_rules_and_writes_through_a_symlink() {
        with_home(|c, h| {
            fs::create_dir_all(h.join("real")).unwrap();
            fs::write(
                h.join("real/settings.json"),
                r#"{"permissions": {"allow": ["Bash(make *)"], "deny": ["Bash(rm *)"]}, "env": {"A": "1"}}"#,
            )
            .unwrap();
            symlink(h.join("real/settings.json"), settings(h)).unwrap();
            assert_eq!(allow(c).0, 0);
            assert_eq!(allow(c).0, 0);
            let t = fs::read_to_string(h.join("real/settings.json")).unwrap();
            assert!(settings(h).is_symlink());
            let rule = format!("Read(/{}/.radin/**)", h.display());
            assert_eq!(t.matches(&rule).count(), 1);
            for kept in ["Bash(make *)", "Bash(rm *)", "\"A\": \"1\""] {
                assert!(t.contains(kept), "{kept}");
            }
        });
    }

    #[test]
    fn allow_collapses_an_existing_duplicate_of_its_rule() {
        with_home(|c, h| {
            let rule = format!("Read(/{}/.radin/**)", h.display());
            fs::write(
                settings(h),
                format!(r#"{{"permissions": {{"allow": ["{rule}", "Bash(ls)", "{rule}"]}}}}"#),
            )
            .unwrap();
            assert_eq!(allow(c).0, 0);
            let t = fs::read_to_string(settings(h)).unwrap();
            assert_eq!(t.matches(&rule).count(), 1, "{t}");
            assert!(t.contains("Bash(ls)"));
        });
    }

    #[test]
    fn allow_keeps_another_homes_rule_once() {
        with_home(|c, h| {
            let other = "Read(//Users/other/.radin/**)";
            fs::write(
                settings(h),
                format!(r#"{{"permissions": {{"allow": ["{other}", "Bash(ls)", "{other}", "Bash(ls)"]}}}}"#),
            )
            .unwrap();
            assert_eq!(allow(c).0, 0);
            let t = fs::read_to_string(settings(h)).unwrap();
            assert_eq!(t.matches(other).count(), 1, "{t}");
            assert_eq!(t.matches("Bash(ls)").count(), 2, "{t}");
        });
    }

    #[test]
    fn allow_writes_a_rule_per_spelling_of_a_symlinked_radin_home() {
        with_home(|c, h| {
            fs::create_dir_all(h.join("rcfg")).unwrap();
            symlink(h.join("rcfg"), h.join(".radin")).unwrap();
            fs::write(
                settings(h),
                r#"{"permissions": {"allow": ["Bash(make *)"]}}"#,
            )
            .unwrap();
            assert_eq!(allow(c).0, 0);
            let t = fs::read_to_string(settings(h)).unwrap();
            assert!(t.contains(&format!("Read(/{}/.radin/**)", h.display())));
            assert!(t.contains(&format!("Read(/{}/rcfg/**)", h.display())));
            assert_eq!(unallow(c).0, 0);
            let t = fs::read_to_string(settings(h)).unwrap();
            assert!(!t.contains(".radin") && !t.contains("rcfg") && t.contains("Bash(make *)"));
        });
    }

    #[test]
    fn unallow_removes_new_legacy_and_duplicate_rules_and_keeps_a_foreign_one() {
        with_home(|c, h| {
            let d = h.display();
            fs::write(
                settings(h),
                format!(
                    r#"{{"permissions": {{"allow": ["Read(//x/**)", "Read(/{d}/.claude/.radin/**)", "Read(/{d}/.radin/**)", "Read(/{d}/.radin/**)"]}}}}"#
                ),
            )
            .unwrap();
            assert_eq!(unallow(c).0, 0);
            let t = fs::read_to_string(settings(h)).unwrap();
            assert!(!t.contains(".radin") && t.contains("Read(//x/**)"));
        });
    }

    #[test]
    fn unallow_legacy_drops_both_claude_spellings_and_keeps_the_new_rule() {
        with_home(|c, h| {
            fs::remove_dir(h.join(".claude")).unwrap();
            fs::create_dir_all(h.join("realclaude")).unwrap();
            symlink(h.join("realclaude"), h.join(".claude")).unwrap();
            let d = h.display();
            fs::write(
                settings(h),
                format!(
                    r#"{{"permissions": {{"allow": ["Read(//x/**)", "Read(/{d}/.claude/.radin/**)", "Read(/{d}/realclaude/.radin/**)", "Read(/{d}/.radin/**)"]}}}}"#
                ),
            )
            .unwrap();
            assert_eq!(unallow_legacy(c).0, 0);
            let t = fs::read_to_string(settings(h)).unwrap();
            assert!(!t.contains("/.claude/.radin") && !t.contains("realclaude/.radin"));
            assert!(t.contains(&format!("Read(/{d}/.radin/**)")) && t.contains("Read(//x/**)"));
        });
    }

    #[test]
    fn allow_refuses_invalid_json_and_leaves_it_alone() {
        with_home(|c, h| {
            fs::write(settings(h), "{bad").unwrap();
            assert_ne!(allow(c).0, 0);
            assert_eq!(fs::read_to_string(settings(h)).unwrap(), "{bad");
        });
    }
}
