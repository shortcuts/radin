use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn radin_home(home: &Path) -> PathBuf {
    home.join(".radin")
}

#[derive(Debug, PartialEq, Eq)]
pub struct Namespace {
    pub repo_root: PathBuf,
    pub namespace_dir: PathBuf,
    pub backlog_index: PathBuf,
    pub backlog_tasks_dir: PathBuf,
    pub git_dir: String,
    pub git_common_dir: String,
    pub created: bool,
}

pub(crate) fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A checkout read from its files. radin asks this on every nested call, and one git process costs 10 to 30 ms.
pub(crate) struct Repo {
    pub top: PathBuf,
    git_dir: PathBuf,
    common: PathBuf,
}

impl Repo {
    /// `None` outside a repo and for each setup only git resolves: bare, `core.worktree`, reftable, `GIT_*` overrides.
    pub fn at(cwd: &Path) -> Option<Repo> {
        const OVERRIDES: [&str; 4] = [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_COMMON_DIR",
            "GIT_CEILING_DIRECTORIES",
        ];
        if OVERRIDES.iter().any(|k| std::env::var_os(k).is_some()) {
            return None;
        }
        let cwd = cwd.canonicalize().ok()?;
        for dir in cwd.ancestors() {
            let dot = dir.join(".git");
            let git_dir = if dot.is_dir() {
                dot
            } else if let Ok(t) = fs::read_to_string(&dot) {
                dir.join(t.strip_prefix("gitdir:")?.trim())
                    .canonicalize()
                    .ok()?
            } else if dir.join("HEAD").is_file() && dir.join("objects").is_dir() {
                return None;
            } else {
                continue;
            };
            let common = match fs::read_to_string(git_dir.join("commondir")) {
                Ok(t) => git_dir.join(t.trim()).canonicalize().ok()?,
                Err(_) => git_dir.clone(),
            };
            let config = fs::read_to_string(common.join("config")).ok()?;
            let odd = config.lines().any(|l| {
                let l = l.trim().to_ascii_lowercase();
                l.starts_with("worktree") || (l.starts_with("bare") && !l.ends_with("false"))
            });
            if odd || !git_dir.join("HEAD").is_file() || common.join("reftable").exists() {
                return None;
            }
            return Some(Repo {
                top: dir.to_path_buf(),
                git_dir,
                common,
            });
        }
        None
    }

    /// The checked-out branch, empty when HEAD is detached.
    fn branch(&self) -> String {
        fs::read_to_string(self.git_dir.join("HEAD"))
            .ok()
            .and_then(|t| {
                t.trim()
                    .strip_prefix("ref: refs/heads/")
                    .map(str::to_string)
            })
            .unwrap_or_default()
    }

    /// Every branch whose name starts with `prefix`, sorted by name as git lists them.
    pub fn branches(&self, prefix: &str) -> BTreeSet<String> {
        let heads = self.common.join("refs/heads");
        let mut out: BTreeSet<String> = self.packed().filter(|b| b.starts_with(prefix)).collect();
        // The part of `prefix` up to its last `/` is a directory of loose refs.
        let base = prefix.rfind('/').map_or("", |i| &prefix[..i]);
        let mut dirs = vec![base.to_string()];
        while let Some(d) = dirs.pop() {
            let entries = fs::read_dir(heads.join(&d)).into_iter().flatten().flatten();
            for e in entries {
                let name = e.file_name().to_string_lossy().into_owned();
                let name = if d.is_empty() {
                    name
                } else {
                    format!("{d}/{name}")
                };
                if e.path().is_dir() {
                    dirs.push(name);
                } else if name.starts_with(prefix) && !name.ends_with(".lock") {
                    out.insert(name);
                }
            }
        }
        out
    }

    pub fn has_branch(&self, name: &str) -> bool {
        self.common.join("refs/heads").join(name).is_file() || self.packed().any(|b| b == name)
    }

    fn packed(&self) -> impl Iterator<Item = String> {
        let text = fs::read_to_string(self.common.join("packed-refs")).unwrap_or_default();
        text.lines()
            .filter_map(|l| l.split_once(" refs/heads/"))
            .map(|(_, b)| b.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }
}

fn ask_git(cwd: &Path) -> (PathBuf, String, String, String) {
    let revs = git(
        cwd,
        &[
            "rev-parse",
            "--show-toplevel",
            "--git-dir",
            "--git-common-dir",
        ],
    )
    .unwrap_or_default();
    let mut l = revs.lines();
    let root = match l.next() {
        Some(r) if !r.is_empty() => PathBuf::from(r),
        _ => cwd.to_path_buf(),
    };
    let mut next = || l.next().unwrap_or("").to_string();
    let (git_dir, common) = (next(), next());
    let branch = if git_dir == common {
        String::new()
    } else {
        git(cwd, &["symbolic-ref", "--short", "-q", "HEAD"]).unwrap_or_default()
    };
    (root, git_dir, common, branch.trim_end().to_string())
}

/// The top directory of the checkout that holds `cwd`.
pub(crate) fn toplevel(cwd: &Path) -> Option<String> {
    match Repo::at(cwd) {
        Some(r) => Some(r.top.to_string_lossy().into_owned()),
        None => git(cwd, &["rev-parse", "--show-toplevel"])
            .map(|s| s.trim_end_matches('\n').to_string()),
    }
}

/// The main checkout of the repo when `root` is a linked worktree of it. `None` for a bare repo or a submodule.
fn main_checkout(cwd: &Path, git_dir: &str, common: &str) -> Option<PathBuf> {
    if git_dir == common {
        return None;
    }
    // git prints one of the two relative to a subdirectory.
    let full = |p: &str| cwd.join(p).canonicalize().ok();
    let (own, common) = (full(git_dir)?, full(common)?);
    if own == common || common.file_name()? != ".git" {
        return None;
    }
    common.parent().map(Path::to_path_buf)
}

/// A checkout that records its own tasks: it tracks `.radin/`, or an older radin wrote there.
fn has_backlog(root: &Path) -> bool {
    root.join(".radin/backlog/index.jsonl").exists()
        || [".claude/.radin", ".agents/.radin"]
            .iter()
            .any(|d| root.join(d).is_dir())
}

impl Namespace {
    /// `repo_root` is the checkout git commands run in. The state directory of a linked worktree without a backlog is the main checkout's, because git deletes ignored files with the worktree.
    pub fn locate(cwd: &Path) -> Namespace {
        let (mut root, git_dir, common, branch) = match Repo::at(cwd) {
            Some(r) => {
                let b = if r.git_dir == r.common {
                    String::new()
                } else {
                    r.branch()
                };
                let text = |p: PathBuf| p.to_string_lossy().into_owned();
                (r.top, text(r.git_dir), text(r.common), b)
            }
            None => ask_git(cwd),
        };
        let main = main_checkout(cwd, &git_dir, &common);
        if git_dir != common {
            let id = branch.strip_prefix("radin/").unwrap_or("");
            let parent = root
                .to_str()
                .and_then(|r| r.strip_suffix(&format!("-{id}")));
            if let (false, Some(p)) = (id.is_empty(), parent) {
                let p = PathBuf::from(p);
                if p != root && p.join(".git").exists() {
                    root = p;
                }
            }
        }
        let home = main.filter(|_| !has_backlog(&root));
        let namespace_dir = home.as_ref().unwrap_or(&root).join(".radin");
        Namespace {
            backlog_index: namespace_dir.join("backlog/index.jsonl"),
            backlog_tasks_dir: namespace_dir.join("backlog/tasks"),
            created: !namespace_dir.exists(),
            git_dir,
            git_common_dir: common,
            repo_root: root,
            namespace_dir,
        }
    }

    /// The checkout that holds the state directory.
    pub fn state_root(&self) -> &Path {
        self.namespace_dir.parent().unwrap_or(&self.repo_root)
    }

    pub fn ensure_dirs(&self) -> io::Result<()> {
        for d in ["state/facts", "plans", "reviews", "backlog/tasks"] {
            fs::create_dir_all(self.namespace_dir.join(d))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_in(dir: &Path, args: &[&str]) {
        let st = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .status()
            .unwrap();
        assert!(st.success(), "git {args:?}");
    }

    fn work() -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().canonicalize().unwrap();
        (t, p)
    }

    fn proj(w: &Path) -> PathBuf {
        let p = w.join("proj");
        fs::create_dir(&p).unwrap();
        git_in(&p, &["init", "-q"]);
        git_in(&p, &["commit", "-q", "--allow-empty", "-m", "init"]);
        p
    }

    #[test]
    fn radin_home_is_dot_radin() {
        assert_eq!(radin_home(Path::new("/h")), PathBuf::from("/h/.radin"));
    }

    #[test]
    fn resolves_to_repo_root_from_a_subdirectory_and_creates_dirs() {
        let (_t, w) = work();
        let p = proj(&w);
        fs::create_dir(p.join("sub")).unwrap();
        let ns = Namespace::locate(&p.join("sub"));
        assert_eq!(ns.repo_root, p);
        assert_eq!(ns.backlog_index, p.join(".radin/backlog/index.jsonl"));
        assert_eq!(ns.backlog_tasks_dir, p.join(".radin/backlog/tasks"));
        assert!(ns.created);
        assert!(!ns.git_dir.is_empty() && !ns.git_common_dir.is_empty());
        assert!(!p.join(".radin").exists());
        ns.ensure_dirs().unwrap();
        for d in ["state/facts", "plans", "reviews", "backlog/tasks"] {
            assert!(p.join(".radin").join(d).is_dir(), "{d}");
        }
        assert!(!Namespace::locate(&p).created);
    }

    #[test]
    fn a_linked_worktree_uses_the_main_backlog_until_it_has_its_own() {
        let (_t, w) = work();
        let p = proj(&w);
        git_in(
            &p,
            &[
                "worktree",
                "add",
                "-q",
                w.join("proj-wt").to_str().unwrap(),
                "-b",
                "feature",
            ],
        );
        let wt = w.join("proj-wt");
        fs::create_dir(wt.join("sub")).unwrap();
        // An older radin left empty directories on every read.
        fs::create_dir_all(wt.join(".radin/backlog/tasks")).unwrap();
        for at in [&wt, &wt.join("sub")] {
            let ns = Namespace::locate(at);
            assert_eq!(ns.repo_root, wt);
            assert_eq!(ns.backlog_index, p.join(".radin/backlog/index.jsonl"));
        }
        // An emptied or tracked index is still the worktree's own.
        fs::write(wt.join(".radin/backlog/index.jsonl"), "").unwrap();
        assert_eq!(Namespace::locate(&wt).namespace_dir, wt.join(".radin"));
    }

    #[test]
    fn a_radin_task_worktree_resolves_to_the_checkout_that_prepared_it() {
        let (_t, w) = work();
        let p = proj(&w);
        git_in(
            &p,
            &[
                "worktree",
                "add",
                "-q",
                w.join("proj-wt").to_str().unwrap(),
                "-b",
                "feature",
            ],
        );
        fs::create_dir_all(w.join("proj-wt/.radin/backlog")).unwrap();
        fs::write(w.join("proj-wt/.radin/backlog/index.jsonl"), "").unwrap();
        let task = w.join("proj-wt-fix-a");
        git_in(
            &w.join("proj-wt"),
            &[
                "worktree",
                "add",
                "-q",
                task.to_str().unwrap(),
                "-b",
                "radin/fix-a",
            ],
        );
        let ns = Namespace::locate(&task);
        assert_eq!(ns.repo_root, w.join("proj-wt"));
        assert_eq!(
            ns.backlog_index,
            w.join("proj-wt/.radin/backlog/index.jsonl")
        );
        assert!(!task.join(".claude").exists());
    }

    #[test]
    fn a_radin_task_worktree_resolves_to_a_checkout_that_has_no_state_yet() {
        let (_t, w) = work();
        let p = proj(&w);
        let task = w.join("proj-fix-a");
        git_in(
            &p,
            &[
                "worktree",
                "add",
                "-q",
                task.to_str().unwrap(),
                "-b",
                "radin/fix-a",
            ],
        );
        assert_eq!(Namespace::locate(&task).repo_root, p);
    }

    #[test]
    fn branches_come_from_loose_and_packed_refs_and_match_git() {
        let (_t, w) = work();
        let p = proj(&w);
        for b in ["radin/a.1", "radin/wip/x", "radin/b", "radinx"] {
            git_in(&p, &["branch", b]);
        }
        git_in(&p, &["pack-refs", "--all"]);
        git_in(&p, &["branch", "radin/c"]);
        git_in(&p, &["branch", "-D", "radin/b"]);
        let r = Repo::at(&p).unwrap();
        let got: Vec<String> = r.branches("radin/").into_iter().collect();
        assert_eq!(got, ["radin/a.1", "radin/c", "radin/wip/x"]);
        for (b, want) in [
            ("radin/a.1", true),
            ("radin/c", true),
            ("radin/b", false),
            ("radin", false),
        ] {
            assert_eq!(r.has_branch(b), want, "{b}");
        }
    }

    #[test]
    fn a_setup_only_git_resolves_is_left_to_git() {
        let (_t, w) = work();
        let p = proj(&w);
        assert!(Repo::at(&p.join(".git")).is_none());
        git_in(&p, &["config", "core.worktree", w.to_str().unwrap()]);
        assert!(Repo::at(&p).is_none());
        assert_eq!(Namespace::locate(&p).repo_root, w);
    }

    #[test]
    fn falls_back_to_cwd_outside_git() {
        let (_t, w) = work();
        let plain = w.join("plain dir");
        fs::create_dir(&plain).unwrap();
        let ns = Namespace::locate(&plain);
        assert_eq!(ns.repo_root, plain);
        assert_eq!(ns.namespace_dir, plain.join(".radin"));
        assert!(ns.git_dir.is_empty() && ns.git_common_dir.is_empty());
    }
}
