use super::git::g;
use std::path::Path;

pub fn is_test_path(p: &str) -> bool {
    p.starts_with("tests/")
        || p.starts_with("test/")
        || p.contains("/tests/")
        || p.contains("/test/")
        || p.contains("/__tests__/")
        || p.ends_with(".bats")
        || ["_test.", ".test.", "_spec.", ".spec."]
            .iter()
            .any(|s| p.contains(s))
}

/// Files that judge a change: CI workflows, build and lint config, and the rubric files.
pub fn is_verify_path(p: &str) -> bool {
    p.starts_with(".github/workflows/")
        || [
            ".gitlab-ci.yml",
            "Makefile",
            "REVIEW.md",
            "CLAUDE.md",
            "CONTRIBUTING.md",
            ".pre-commit-config.yaml",
            "rustfmt.toml",
            "clippy.toml",
        ]
        .contains(&p)
        || p.starts_with(".eslintrc")
        || p.starts_with("eslint.config.")
}

/// Comma-joined verification files that `from..hash`, or commit `hash` alone when `from` is empty, changes and the plan does not list.
pub fn verify_edits(dir: &Path, from: &str, hash: &str, plan: &[String]) -> String {
    if hash.is_empty() {
        return String::new();
    }
    let alone = ["diff-tree", "--no-commit-id", "--name-only", "-r", "--root"];
    let mut args = if from.is_empty() {
        alone.to_vec()
    } else {
        vec!["diff", "--name-only", from]
    };
    args.push(hash);
    let files = g(dir, &args).unwrap_or_default();
    files
        .lines()
        .filter(|f| is_verify_path(f) && !plan_covers_file(dir, f, plan))
        .collect::<Vec<_>>()
        .join(",")
}

const TEST_DEFS: &[&str] = &[
    "def test_",
    "async def test_",
    "func Test",
    "it(",
    "test(",
    "it.each",
    "test.each",
    "@Test",
    "@test ",
];
const RUST_TEST_DEFS: &[&str] = &["#[test]", "#[tokio::test", "#[rstest"];
const SKIPS: &[&str] = &[
    "#[ignore",
    ".skip(",
    "xit(",
    "xtest(",
    "xdescribe(",
    "@pytest.mark.skip",
    "@unittest.skip",
    "pytest.skip(",
    "t.Skip(",
    "@Disabled",
    "@Ignore",
];
const SUPPRESSIONS: &[&str] = &[
    "#[allow(",
    "#![allow(",
    "eslint-disable",
    "@ts-ignore",
    "@ts-expect-error",
    "@ts-nocheck",
    "# noqa",
    "//nolint",
    "# type: ignore",
    "rubocop:disable",
    "pylint: disable",
    "@SuppressWarnings",
    "shellcheck disable",
];

/// True when `line` holds a marker outside a string literal: a quote right before it marks a literal. A marker inside a longer name does not count: `os.Exit(` is not `xit(`.
fn marks(line: &str, markers: &[&str]) -> bool {
    markers.iter().any(|m| {
        let word = m.starts_with(|c: char| c.is_alphanumeric());
        line.match_indices(m).any(|(i, _)| {
            !line[..i].ends_with(|c: char| matches!(c, '"' | '\'') || (word && c.is_alphanumeric()))
        })
    })
}

/// How a unified diff weakens a check: tests or asserts removed on net, skips or lint suppressions added.
pub fn weakened_in(diff: &str) -> Vec<String> {
    #[derive(Default)]
    struct F {
        path: String,
        tests: (usize, usize),
        asserts: (usize, usize),
        skip: bool,
        suppress: bool,
    }
    let mut files: Vec<F> = Vec::new();
    for l in diff.lines() {
        if let Some(rest) = l.strip_prefix("diff --git ") {
            let path = rest.rsplit_once(" b/").map_or(rest, |(_, b)| b);
            files.push(F {
                path: path.to_string(),
                ..F::default()
            });
            continue;
        }
        let Some(f) = files.last_mut() else { continue };
        if l.starts_with("+++") || l.starts_with("---") {
            continue;
        }
        let (added, body) = match (l.strip_prefix('+'), l.strip_prefix('-')) {
            (Some(b), _) => (true, b),
            (_, Some(b)) => (false, b),
            _ => continue,
        };
        let t = body.trim_start();
        let in_test = is_test_path(&f.path);
        let side = |c: &mut (usize, usize)| if added { c.0 += 1 } else { c.1 += 1 };
        if RUST_TEST_DEFS.iter().any(|m| t.starts_with(m))
            || (in_test && TEST_DEFS.iter().any(|m| t.starts_with(m)))
        {
            side(&mut f.tests);
        }
        if in_test && (t.contains("assert") || t.contains("expect(")) {
            side(&mut f.asserts);
        }
        if added {
            f.skip |= marks(t, SKIPS);
            f.suppress |= marks(t, SUPPRESSIONS);
        }
    }
    let mut out = Vec::new();
    for f in files {
        for (what, (add, del)) in [("tests", f.tests), ("asserts", f.asserts)] {
            if del > add {
                out.push(format!("{} ({} {what} removed)", f.path, del - add));
            }
        }
        if f.skip {
            out.push(format!("{} (skip added)", f.path));
        }
        if f.suppress {
            out.push(format!("{} (suppression added)", f.path));
        }
    }
    out
}

/// `weakened_in` over `from..hash`, or commit `hash` alone when `from` is empty, joined with "; ".
pub fn weakened(dir: &Path, from: &str, hash: &str) -> String {
    if hash.is_empty() {
        return String::new();
    }
    let mut args = if from.is_empty() {
        vec!["show", "--format="]
    } else {
        vec!["diff", from]
    };
    args.extend(["-U0", "--no-color", hash]);
    let diff = g(dir, &args).unwrap_or_default();
    weakened_in(&diff).join("; ")
}

/// True when `file` is a plan path, or sits under a plan directory (trailing slash, or a directory in `tree`).
pub fn plan_covers_file(tree: &Path, file: &str, plan: &[String]) -> bool {
    plan.iter().any(|p| {
        let p = p.strip_prefix("./").unwrap_or(p);
        if p.is_empty() {
            false
        } else if p.ends_with('/') {
            file.starts_with(p)
        } else {
            file == p || (tree.join(p).is_dir() && file.starts_with(&format!("{p}/")))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_paths_follow_the_convention() {
        for p in [
            "tests/a.sh",
            "x/tests/a",
            "x/__tests__/a",
            "a.bats",
            "a_test.go",
            "a.test.ts",
            "a_spec.rb",
            "a.spec.js",
        ] {
            assert!(is_test_path(p), "{p}");
        }
        for p in ["lib/a.sh", "libtests/a", "attest.sh"] {
            assert!(!is_test_path(p), "{p}");
        }
    }

    #[test]
    fn verify_paths_are_the_files_that_judge_a_change() {
        for p in [
            ".github/workflows/ci.yml",
            "Makefile",
            "REVIEW.md",
            "eslint.config.js",
        ] {
            assert!(is_verify_path(p), "{p}");
        }
        for p in ["src/Makefile.rs", "docs/REVIEW.md", "lib/a.sh"] {
            assert!(!is_verify_path(p), "{p}");
        }
    }

    #[test]
    fn a_diff_that_weakens_a_check_names_each_file_and_how() {
        let diff = r##"diff --git a/tests/a.rs b/tests/a.rs
--- a/tests/a.rs
+++ b/tests/a.rs
@@ -1,9 +1,2 @@
-#[test]
-fn one() {
-    assert_eq!(f(), 1);
-}
-#[test]
-fn two() {
-    assert!(g());
-}
+#[ignore]
diff --git a/src/b.ts b/src/b.ts
--- a/src/b.ts
+++ b/src/b.ts
@@ -1 +1,2 @@
+// eslint-disable-next-line no-explicit-any
 const x: any = 1;
diff --git a/tests/c.py b/tests/c.py
--- a/tests/c.py
+++ b/tests/c.py
@@ -1,3 +1,3 @@
-def test_old():
-    assert old()
+def test_new():
+    assert new()
diff --git a/src/m.rs b/src/m.rs
--- a/src/m.rs
+++ b/src/m.rs
@@ -1 +1,2 @@
+    "#[allow(", ".skip(",
"##;
        assert_eq!(
            weakened_in(diff),
            v(&[
                "tests/a.rs (2 tests removed)",
                "tests/a.rs (2 asserts removed)",
                "tests/a.rs (skip added)",
                "src/b.ts (suppression added)",
            ])
        );
    }

    #[test]
    fn a_marker_inside_a_longer_name_is_not_a_skip() {
        let diff = "diff --git a/main.go b/main.go\n+\tos.Exit(1)\n";
        assert!(weakened_in(diff).is_empty());
        let diff = "diff --git a/a.test.ts b/a.test.ts\n+  xit('x', f);\n";
        assert_eq!(weakened_in(diff), v(&["a.test.ts (skip added)"]));
    }

    #[test]
    fn a_deleted_test_file_counts_and_an_empty_diff_is_clean() {
        let diff = "\
diff --git a/a_test.go b/a_test.go
deleted file mode 100644
--- a/a_test.go
+++ /dev/null
@@ -1,3 +0,0 @@
-func TestA(t *testing.T) {
-\tassert.Equal(t, 1, a())
-}
";
        assert_eq!(
            weakened_in(diff),
            v(&[
                "a_test.go (1 tests removed)",
                "a_test.go (1 asserts removed)"
            ])
        );
        assert!(weakened_in("").is_empty());
    }

    #[test]
    fn a_directory_plan_path_matches_by_prefix_not_by_sibling_name() {
        let t = Path::new("/nonexistent");
        assert!(plan_covers_file(t, "lib/x.sh", &v(&["lib/"])));
        assert!(!plan_covers_file(t, "libx.sh", &v(&["lib/"])));
    }

    #[test]
    fn a_file_plan_path_does_not_accept_a_longer_sibling_name() {
        let t = Path::new("/nonexistent");
        assert!(plan_covers_file(t, "lib/a", &v(&["lib/a"])));
        assert!(!plan_covers_file(t, "lib/ab.sh", &v(&["lib/a"])));
        assert!(plan_covers_file(t, "lib/a", &v(&["./lib/a"])));
    }

    #[test]
    fn an_existing_directory_without_a_slash_matches_by_prefix() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("lib")).unwrap();
        assert!(plan_covers_file(d.path(), "lib/new.sh", &v(&["lib"])));
    }
}
