use super::{commits, digits, exec, ok};
use crate::paths::{git, Namespace};
use crate::{Ctx, Out};
use std::collections::{HashMap, HashSet};
use std::fs;

fn hashes_of(commits_out: &str) -> Vec<String> {
    commits_out
        .lines()
        .filter_map(|l| l.split(' ').next())
        .filter(|h| !h.is_empty())
        .map(str::to_string)
        .collect()
}

/// `git <args>` with one revision per stdin line, so many commits cost one process.
fn batch(c: &Ctx, args: &[&str], lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    exec(c, "git", args, Some(&(lines.join("\n") + "\n")))
        .map(|o| o.1)
        .unwrap_or_default()
}

/// Full hash per revision that names a commit in this repo.
fn resolve_all(c: &Ctx, revs: &[String]) -> HashMap<String, String> {
    let asked: Vec<String> = revs.iter().map(|r| format!("{r}^{{commit}}")).collect();
    let out = batch(
        c,
        &["cat-file", "--batch-check=%(objectname) %(objecttype)"],
        &asked,
    );
    revs.iter()
        .zip(out.lines())
        .filter_map(|(r, l)| Some((r.clone(), l.strip_suffix(" commit")?.to_string())))
        .collect()
}

/// `<author time> <subject>` per full hash.
fn author_keys(c: &Ctx, hashes: &[String]) -> HashMap<String, String> {
    let args = ["log", "--no-walk=unsorted", "--stdin", "--format=%H %at %s"];
    batch(c, &args, hashes)
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(h, k)| (h.to_string(), k.trim_end().to_string()))
        .collect()
}

/// Changed paths per full hash; a commit that changes none is absent.
fn paths_of(c: &Ctx, hashes: &[String]) -> HashMap<String, Vec<String>> {
    let known: HashSet<&String> = hashes.iter().collect();
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let mut cur = String::new();
    for l in batch(c, &["diff-tree", "--stdin", "--name-only", "-r"], hashes).lines() {
        if known.contains(&l.to_string()) {
            cur = l.to_string();
        } else {
            out.entry(cur.clone()).or_default().push(l.to_string());
        }
    }
    out
}

/// Stable patch id per full hash; a merge, root or empty commit is absent.
fn patch_ids(c: &Ctx, hashes: &[String]) -> HashMap<String, String> {
    let diff = batch(c, &["diff-tree", "--stdin", "-p"], hashes);
    exec(c, "git", &["patch-id", "--stable"], Some(&diff))
        .map(|o| o.1)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(pid, h)| (h.trim().to_string(), pid.to_string()))
        .collect()
}

/// The commits of `cands` that carry the same change as a commit of `scope`: same patch, same author time and subject, or same subject.
fn same_change(c: &Ctx, scope: &[String], cands: &[String]) -> HashSet<String> {
    let mut all = scope.to_vec();
    all.extend_from_slice(cands);
    let subject = |k: &str| k.split_once(' ').map_or("", |x| x.1).to_string();
    let keys = author_keys(c, &all);
    let subject_of = |h: &String| keys.get(h).map(|k| subject(k)).unwrap_or_default();
    let subjects: HashSet<String> = scope.iter().map(subject_of).collect();
    let (mut hit, rest): (HashSet<String>, HashSet<String>) = cands
        .iter()
        .cloned()
        .partition(|h| subjects.contains(&subject_of(h)));
    // Equal patches change equal paths, and a path list costs far less than a diff.
    let paths = paths_of(c, &all);
    let wanted: HashSet<&Vec<String>> = scope.iter().filter_map(|h| paths.get(h)).collect();
    let near: Vec<String> = rest
        .into_iter()
        .filter(|h| paths.get(h).is_some_and(|p| wanted.contains(p)))
        .collect();
    if near.is_empty() {
        return hit;
    }
    let ids = patch_ids(c, &[scope, near.as_slice()].concat());
    let scope_ids: HashSet<&String> = scope.iter().filter_map(|h| ids.get(h)).collect();
    hit.extend(
        near.into_iter()
            .filter(|h| ids.get(h).is_some_and(|p| scope_ids.contains(p))),
    );
    hit
}

fn role_of(files: &[String], c: &Ctx) -> &'static str {
    let hit = files.iter().any(|f| {
        fs::read_to_string(c.cwd.join(f))
            .is_ok_and(|t| t.contains("**Finding:**") || t.contains("**Severity:**"))
    });
    if hit {
        "follow-up"
    } else {
        "feature"
    }
}

fn cols_of(ns: &std::path::Path, id: &str, plans: &[String]) -> String {
    let facts = ns.join(format!("state/facts/{id}.md"));
    let plan_col = plans.join(",");
    format!(
        "{}\t{}",
        if plan_col.is_empty() {
            "none"
        } else {
            &plan_col
        },
        if facts.is_file() {
            facts.to_string_lossy().into_owned()
        } else {
            "none".into()
        }
    )
}

fn field_of(text: &str, key: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix(&format!("{key}\t")))
        .unwrap_or("")
        .to_string()
}

pub(super) fn specs(c: &Ctx, arg: &str) -> Out {
    let listed = commits(c, arg);
    if listed.0 != 0 {
        return listed;
    }
    let hashes = hashes_of(&listed.1);
    let ns = Namespace::locate(&c.cwd).namespace_dir;
    let branch = git(&c.cwd, &["symbolic-ref", "--short", "-q", "HEAD"])
        .map(|s| s.trim_end().to_string())
        .unwrap_or_default();
    let reflog = if branch.is_empty() {
        String::new()
    } else {
        git(&c.cwd, &["reflog", "show", "--format=%H", &branch]).unwrap_or_default()
    };
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut done: HashSet<String> = HashSet::new();
    let listing = c.nested(&c.cwd, &["state", "completed-list"]);
    let list = if listing.0 == 0 {
        listing.1
    } else {
        String::new()
    };
    let in_scope = |commit: &str| {
        hashes
            .iter()
            .any(|h| commit.starts_with(h.as_str()) || h.starts_with(commit))
    };
    let in_reflog = |commit: &str| reflog.lines().any(|l| l.starts_with(commit));
    let loose: Vec<String> = list
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(id, h)| !id.is_empty() && h.len() >= 7 && !in_scope(h) && !in_reflog(h))
        .map(|(_, h)| h.to_string())
        .collect();
    let full = resolve_all(c, &loose);
    let cands: Vec<String> = full.values().cloned().collect();
    let same = if cands.is_empty() {
        HashSet::new()
    } else {
        same_change(c, &hashes, &cands)
    };
    for line in list.lines() {
        let (id, commit) = line.split_once('\t').unwrap_or((line, ""));
        if id.is_empty() {
            continue;
        }
        done.insert(id.to_string());
        if commit.len() < 7 {
            continue;
        }
        let mut source = "";
        if in_scope(commit) {
            source = "commit";
        }
        if source.is_empty() {
            if branch.is_empty() && !full.contains_key(commit) {
                return (
                    4,
                    String::new(),
                    format!("radin-scope: commit {commit} of task {id} no longer exists and HEAD has no branch to search the reflog of\n"),
                );
            }
            if in_reflog(commit) {
                source = "reflog";
            }
        }
        if source.is_empty() && full.get(commit).is_some_and(|h| same.contains(h)) {
            source = "patch";
        }
        if source.is_empty() {
            continue;
        }
        let shown = c.nested(&c.cwd, &["state", "completed-show", id]);
        let shown = if shown.0 == 0 { shown.1 } else { String::new() };
        let plans: Vec<String> = field_of(&shown, "plan")
            .split(',')
            .map(|p| p.trim_matches(' ').to_string())
            .collect();
        let role = role_of(&plans, c);
        let created = field_of(&shown, "created");
        rows.push((
            created.clone(),
            format!(
                "{id}\t{created}\t{}\t{commit}\t{source}\t{role}\t{}\n",
                field_of(&shown, "branch"),
                cols_of(&ns, id, &plans)
            ),
        ));
    }
    if !branch.is_empty() {
        let stamps = c.nested(&c.cwd, &["backlog", "stamps", &branch]);
        let stamps = if stamps.0 == 0 {
            stamps.1
        } else {
            String::new()
        };
        for line in stamps.lines() {
            let mut f = line.splitn(3, '\t');
            let (id, created, b) = (
                f.next().unwrap_or(""),
                f.next().unwrap_or(""),
                f.next().unwrap_or(""),
            );
            if id.is_empty() || done.contains(id) {
                continue;
            }
            let meta = c.nested(&c.cwd, &["backlog", "meta", id]);
            let plans: Vec<String> = meta
                .1
                .lines()
                .filter_map(|l| l.strip_prefix("plan\t"))
                .map(str::to_string)
                .collect();
            let tf = c.nested(&c.cwd, &["backlog", "field", id, "TASK_FILE"]);
            let mut files = plans.clone();
            files.extend(tf.1.lines().next().map(str::to_string));
            let role = role_of(&files, c);
            rows.push((
                created.to_string(),
                format!(
                    "{id}\t{created}\t{b}\t\tpending\t{role}\t{}\n",
                    cols_of(&ns, id, &plans)
                ),
            ));
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    ok(rows.into_iter().map(|r| r.1).collect())
}

fn rung_of(line: &str) -> Option<(String, String)> {
    if !line.ends_with(']') {
        return None;
    }
    let b = line.as_bytes();
    for (i, _) in line.match_indices('[') {
        let k = i
            + 1
            + b[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_lowercase())
                .count();
        if k > i + 1 && line[k..].starts_with(": ") && k + 2 < b.len() {
            let t = &line[i + 1..b.len() - 1];
            let (rung, ev) = t.split_once(": ").unwrap_or((t, ""));
            return Some((rung.to_string(), ev.to_string()));
        }
    }
    None
}

pub(super) fn bucket(text: &str) -> String {
    let mut out = String::new();
    for l in text.lines().filter(|l| !l.is_empty()) {
        let sev = l.split_whitespace().next().unwrap_or("");
        let (rung, ev) = rung_of(l).unwrap_or_default();
        let b = if !matches!(sev, "critical" | "warning" | "nit") || rung.is_empty() {
            "unparsed"
        } else if sev == "nit" {
            "noted"
        } else if rung == "traced"
            || rung == "ran"
            || ev.contains('"')
            || ["AGENTS", "CLAUDE", "CONTRIBUTING"]
                .iter()
                .any(|n| ev.contains(&format!("{n}.md")))
        {
            "act-on"
        } else {
            "consider"
        };
        out += &format!("{b}\t{l}\n");
    }
    out
}

pub(super) fn attribute(c: &Ctx, arg: &str) -> Out {
    let listed = commits(c, arg);
    if listed.0 != 0 {
        return listed;
    }
    let hashes = hashes_of(&listed.1);
    let mut out = String::new();
    for cite in c.stdin.lines().filter(|l| !l.is_empty()) {
        let (p, l) = cite.rsplit_once(':').unwrap_or((cite, cite));
        let p = p.strip_prefix("./").unwrap_or(p);
        let l = l.split('-').next().unwrap_or("");
        let (mut task, mut plan, mut covers) = (String::new(), String::new(), String::new());
        if digits(l) {
            let range = format!("{l},{l}");
            let h = git(&c.cwd, &["blame", "--porcelain", "-L", &range, "--", p])
                .and_then(|t| {
                    t.lines()
                        .next()
                        .and_then(|f| f.split(' ').next())
                        .map(str::to_string)
                })
                .unwrap_or_default();
            let valid = !h.is_empty()
                && h.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
            if valid && hashes.contains(&h) {
                let t = c.nested(&c.cwd, &["state", "trace", &h]);
                task = field_of(&t.1, "task");
                plan = field_of(&t.1, "plan");
                if !plan.is_empty() {
                    let r = c.nested(&c.cwd, &["state", "plan-covers", &plan, p]);
                    if r.0 != 0 {
                        return (r.0, out, r.2);
                    }
                    covers = r.1.trim_end_matches('\n').to_string();
                }
            }
        }
        let none = |s: String| if s.is_empty() { "none".to_string() } else { s };
        out += &format!("{cite}\t{}\t{}\t{}\n", none(task), none(plan), none(covers));
    }
    ok(out)
}
