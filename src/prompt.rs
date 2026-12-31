use crate::paths::{git, Namespace};
use crate::{Ctx, Host, Out};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const NAME_MAX: usize = 64;

/// The Agent tool caps names at 64 characters; a cut name gets a hash tag so it stays unique.
pub fn agent_name(kind: &str, task_id: &str) -> String {
    let full = format!("radin-{kind}-{task_id}");
    if full.len() <= NAME_MAX {
        return full;
    }
    let tag: String = Sha256::digest(full.as_bytes())
        .iter()
        .take(6)
        .map(|x| format!("{x:02x}"))
        .collect();
    let head: String = full.chars().take(NAME_MAX - tag.len() - 1).collect();
    format!("{}-{tag}", head.trim_end_matches('-'))
}

type R<T> = Result<T, Out>;

fn die<T>(m: impl AsRef<str>) -> R<T> {
    Err((1, String::new(), format!("radin-prompt: {}\n", m.as_ref())))
}

fn json_field(text: &str, key: &str) -> String {
    let head = format!("\"{key}\":\"");
    text.split_once(&head)
        .and_then(|(_, r)| r.split_once('"'))
        .map_or_else(String::new, |(v, _)| v.to_string())
}

fn chomp(s: &str) -> &str {
    s.trim_end_matches('\n')
}

pub(crate) fn fence(text: &str) -> String {
    let mut on = false;
    let mut out = String::new();
    for l in text.lines() {
        if l == "```" {
            on = !on;
        } else if on {
            out += l;
            out.push('\n');
        }
    }
    chomp(&out).to_string()
}

fn strip_guards(text: &str, active: &str) -> String {
    let mut skip = false;
    let mut out = String::new();
    for l in text.lines() {
        if let Some(rest) = l.strip_prefix("<!-- if:") {
            let name = rest.strip_suffix(" -->").unwrap_or(rest);
            let (neg, name) = match name.strip_prefix('!') {
                Some(n) => (true, n),
                None => (false, name),
            };
            let on = active.contains(&format!(" {name} "));
            skip = if neg { on } else { !on };
        } else if l == "<!-- end -->" {
            skip = false;
        } else if !skip {
            out += l;
            out.push('\n');
        }
    }
    chomp(&out).to_string()
}

fn tick_line(text: &str, key: &str) -> Option<String> {
    let head = format!("`{key}: \"");
    text.lines().find_map(|l| {
        l.strip_prefix(&head)
            .and_then(|r| r.strip_suffix("\"`"))
            .filter(|v| !v.contains('"'))
            .map(str::to_string)
    })
}

struct Dispatch {
    model: String,
    effort: String,
}

impl Dispatch {
    fn print(&self, name: &str, path: &Path) -> Out {
        let mut s = String::new();
        if !self.model.is_empty() {
            s += &format!("model\t{}\n", self.model);
        }
        if !self.effort.is_empty() {
            s += &format!("effort\t{}\n", self.effort);
        }
        s += &format!("name\t{name}\n");
        (
            0,
            s + &format!("prompt\t{}\n", path.display()),
            String::new(),
        )
    }

    /// Takes the template's `model-<level>` and `effort-<level>` lines.
    fn use_level(&mut self, template: &str, level: &str, path: &Path) -> R<()> {
        let key = format!("model-{level}");
        let Some(model) = tick_line(template, &key).filter(|m| !m.is_empty()) else {
            return die(format!("no {key} line in {}", path.display()));
        };
        self.model = model;
        self.effort = tick_line(template, &format!("effort-{level}")).unwrap_or_default();
        Ok(())
    }
}

/// `task-next` counts the attempt before it renders. A task with no claim has no failed attempt either.
fn first_attempt(c: &Ctx, root: &Path, id: &str) -> bool {
    c.nested(root, &["state", "stuck"])
        .1
        .lines()
        .filter_map(|l| l.strip_prefix(id)?.strip_prefix('\t'))
        .all(|rest| rest.split('\t').next() == Some("1"))
}

fn read_fenced(dir: &Path, name: &str, what: &str) -> R<String> {
    let p = dir.join(name);
    let text = fence(&fs::read_to_string(&p).unwrap_or_default());
    if text.is_empty() {
        return die(format!("no fenced {what} in {}", p.display()));
    }
    Ok(text)
}

fn write_prompt(ns: &Path, file: &str, body: &str) -> R<PathBuf> {
    let dir = ns.join("state/prompts");
    let out = dir.join(file);
    let _ = fs::create_dir_all(ns.join("state/facts"));
    fs::create_dir_all(&dir)
        .and_then(|()| fs::write(&out, format!("{body}\n")))
        .or_else(|e| die(format!("cannot write {}: {e}", out.display())))?;
    Ok(out)
}

pub(crate) fn md_dir(c: &Ctx) -> PathBuf {
    let flat = c.home.join(".radin/lib");
    let dir = c.home.join(format!(".radin/hosts/{}/lib", c.host.as_str()));
    if dir.is_dir() {
        dir
    } else {
        flat
    }
}

pub fn run(c: &Ctx, args: &[String]) -> Out {
    match build(c, args) {
        Ok(o) | Err(o) => o,
    }
}

fn build(c: &Ctx, args: &[String]) -> R<Out> {
    let a = |i: usize| args.get(i).map_or("", String::as_str);
    let (kind, id, extra) = (a(0), a(1), a(2));
    if kind.is_empty() || (id.is_empty() && kind != "gate" && kind != "merge") {
        return die("usage: radin prompt <execution|debug|factfind> <id> [<failure|question>] | gate [--lane <epic>] | merge [<branch>...] | sync <id> | sync --lane <epic> <dir>");
    }
    if !["execution", "debug", "factfind", "gate", "merge", "sync"].contains(&kind) {
        return die(format!("unknown prompt kind: {kind}"));
    }
    let dir = md_dir(c);
    let template = dir.join(format!("radin-prompt-{kind}.md"));
    let Ok(ttext) = fs::read_to_string(&template) else {
        return die(format!("no template file: {}", template.display()));
    };
    match kind {
        "debug" if extra.is_empty() => {
            return die("the debug prompt needs the failure reason as its third argument")
        }
        "factfind" if extra.is_empty() => {
            return die("the factfind prompt needs the question as its third argument")
        }
        _ => {}
    }
    let mut d = Dispatch {
        model: tick_line(&ttext, "model").unwrap_or_default(),
        effort: tick_line(&ttext, "effort").unwrap_or_default(),
    };
    if d.model.is_empty() && c.host != Host::Agents {
        return die(format!("no model line in {}", template.display()));
    }
    let mut body = fence(&ttext);
    if body.is_empty() {
        return die(format!("no fenced prompt in {}", template.display()));
    }
    let leaf = read_fenced(&dir, "radin-leaf-contract.md", "contract")?;
    let comment = read_fenced(&dir, "radin-comment-rule.md", "rule")?;
    let test = read_fenced(&dir, "radin-test-rule.md", "rule")?;
    let explore = read_fenced(&dir, "radin-explore-rule.md", "rule")?;
    let open = read_fenced(&dir, "radin-open-decisions.md", "rule")?;
    let complexity = read_fenced(&dir, "radin-complexity-rule.md", "rule")?;
    let planning = read_fenced(&dir, "radin-planning-rule.md", "rule")?;
    let risk = read_fenced(&dir, "radin-risk-rule.md", "rule")?;
    let n = Namespace::locate(&c.cwd);
    let (root, ns) = (n.repo_root, n.namespace_dir);
    let sub = |body: &mut String, token: &str, value: &str| *body = body.replace(token, value);

    if kind == "gate" {
        let lane = id == "--lane";
        if lane && extra.is_empty() {
            return die("usage: gate --lane <epic>");
        }
        let map = if lane {
            c.nested(&root, &["state", "lane-gate", extra, "--map"])
        } else {
            c.nested(&root, &["state", "gate-map"])
        };
        if map.0 != 0 || (lane && map.1.is_empty()) {
            return die(if lane {
                "no merged lane to gate"
            } else {
                "no session commit is waiting for a gate"
            });
        }
        let (map_line, rest) = match map.1.split_once('\n') {
            Some((m, rest)) if lane => (m, rest),
            _ => (chomp(&map.1), ""),
        };
        let previous = rest
            .lines()
            .filter_map(|l| l.strip_prefix("previous\t"))
            .collect::<Vec<_>>()
            .join("; ");
        let from = rest
            .lines()
            .find_map(|l| l.strip_prefix("from\t"))
            .unwrap_or("");
        let high = lane && map.1.lines().any(|l| l == "risk\thigh");
        let active = if lane {
            match (previous.is_empty(), high) {
                (true, false) => " ",
                (false, false) => " GATE_PREVIOUS ",
                (true, true) => " GATE_REVIEW ",
                (false, true) => " GATE_PREVIOUS GATE_REVIEW ",
            }
        } else if ns.join("state/gate-reviewed").exists() {
            " GATE_SESSION "
        } else {
            " GATE_SESSION GATE_FILE GATE_REVIEW "
        };
        if lane && !high && previous.is_empty() && !d.model.is_empty() {
            d.use_level(&ttext, "medium", &template)?;
        }
        let mut active = active.to_string();
        if !from.is_empty() {
            active += "GATE_FROM ";
        }
        let mut checks = String::new();
        if lane {
            active += "GATE_LANE ";
        } else {
            checks = c.nested(&root, &["state", "gate-check"]).1;
            if !checks.is_empty() {
                active += "GATE_CHECKS ";
            }
        }
        body = strip_guards(&body, &active);
        sub(&mut body, "LEAF_CONTRACT", &leaf);
        sub(&mut body, "PLANNING_RULE", &planning);
        sub(&mut body, "COMPLEXITY_RULE", &complexity);
        sub(&mut body, "GATE_CHECK_ROWS", chomp(&checks));
        sub(&mut body, "GATE_MAP", map_line);
        sub(&mut body, "GATE_PREVIOUS", &previous);
        let mut cols = map_line.split('\t').skip(1);
        let (tip, merged) = (cols.next().unwrap_or(""), cols.nth(1).unwrap_or(""));
        // A merge recorded before `from` existed still names its commit.
        let first = format!("{merged}^");
        sub(
            &mut body,
            "GATE_FROM",
            if from.is_empty() { &first } else { from },
        );
        sub(&mut body, "GATE_TIP", tip);
        let file = if lane {
            format!("session-gate-lane-{extra}.md")
        } else {
            "session-gate.md".into()
        };
        let out = write_prompt(&ns, &file, &body)?;
        return Ok(d.print("radin-gate", &out));
    }
    if kind == "sync" {
        let by_epic = id == "--lane";
        if by_epic && (a(2).is_empty() || a(3).is_empty()) {
            return die("usage: sync --lane <epic> <dir>");
        }
        let dir = if by_epic {
            (0, format!("{}\n", a(3)), String::new())
        } else {
            c.nested(&root, &["state", "task-dir", id])
        };
        let base = fs::read_to_string(ns.join("state/baseline.json"))
            .map(|t| json_field(&t, "base_branch"))
            .unwrap_or_default();
        let base = if base.is_empty() {
            git(&root, &["rev-parse", "--abbrev-ref", "HEAD"])
                .map(|b| chomp(&b).to_string())
                .filter(|b| b != "HEAD" && !b.starts_with("radin/"))
                .unwrap_or_default()
        } else {
            base
        };
        if base.is_empty() {
            return die("no base branch");
        }
        let list = c.nested(&root, &["backlog", "list", "--order", "created"]);
        let tracked = if by_epic {
            String::new()
        } else {
            c.nested(&root, &["state", "task-lane", id]).1
        };
        let lane = if by_epic {
            a(2).to_string()
        } else if !chomp(&tracked).is_empty() {
            chomp(&tracked).to_string()
        } else {
            list.1
                .lines()
                .map(|l| l.split('\x1f').collect::<Vec<_>>())
                .find(|f| f[0] == id)
                .and_then(|f| f.get(3).map(|e| crate::backlog::epic_of(e)))
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "maintenance".into())
        };
        body = strip_guards(&body, " ");
        sub(&mut body, "LEAF_CONTRACT", &leaf);
        sub(&mut body, "SYNC_DIR", chomp(&dir.1));
        sub(&mut body, "SYNC_BASE", &base);
        sub(&mut body, "SYNC_LANE", &lane);
        let name = if by_epic {
            format!("lane-{lane}")
        } else {
            id.to_string()
        };
        let out = write_prompt(&ns, &format!("session-sync-{name}.md"), &body)?;
        return Ok(d.print("radin-sync", &out));
    }
    if kind == "merge" {
        if args.len() < 2 {
            return die("usage: merge <branch>...");
        }
        let left = c.nested(&root, &["state", "leftovers"]);
        if left.0 != 0 {
            return die("no leftover branch to merge");
        }
        let base = left
            .1
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("base\t"))
            .unwrap_or("");
        let mut branches = Vec::new();
        for b in &args[1..] {
            let Some(tip) = git(&root, &["rev-parse", "--short=12", b]) else {
                return die(format!("no such branch: {b}"));
            };
            branches.push(format!("{b} ({})", chomp(&tip)));
        }
        sub(&mut body, "LEAF_CONTRACT", &leaf);
        sub(&mut body, "MERGE_BASE", base);
        sub(&mut body, "MERGE_BRANCHES", &branches.join(", "));
        let out = write_prompt(&ns, "session-merge.md", &body)?;
        return Ok(d.print("radin-merge", &out));
    }

    let field = |name: &str| -> Option<String> {
        let o = c.nested(&root, &["backlog", "field", id, name]);
        (o.0 == 0).then(|| chomp(&o.1).to_string())
    };
    let task_id = field("TASK_ID").unwrap_or_default();
    if task_id.is_empty() {
        return die(format!("no backlog task matches: {id}"));
    }
    let task_file = field("TASK_FILE").unwrap_or_default();
    let category = field("CATEGORY").unwrap_or_default();
    let plan_paths = field("PLAN_PATHS").unwrap_or_default();
    let plan_first = kind == "execution" && plan_paths.is_empty() && field("PLANNING").is_some();
    let skills = match field("SKILLS").unwrap_or_default() {
        s if s == "none" => String::new(),
        s => s
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
            .join("; "),
    };
    let acceptance = field("ACCEPTANCE").unwrap_or_default();
    let facts = field("FACTS").unwrap_or_default();
    let location = field("LOCATION").unwrap_or_default();
    let epic = field("EPIC_CONTEXT").unwrap_or_default();
    let Some(task_body) = field("TASK_BODY") else {
        return die(format!("task file is empty or missing: {task_file}"));
    };

    if kind == "execution" && !plan_first && !d.model.is_empty() {
        let level = field("COMPLEXITY").unwrap_or_default();
        if ["low", "medium"].contains(&level.as_str()) && first_attempt(c, &root, &task_id) {
            d.use_level(&ttext, &level, &template)?;
        }
    }

    let can_split = kind == "execution"
        && field("COMPLEXITY").as_deref() != Some("low")
        && crate::state::split::allowed(&ns.join("state"), &task_id);

    // Alone in its run, a task would only wait for the gate to run the same check.
    let shared_checks = kind == "execution"
        && (c
            .nested(&root, &["state", "steps-list"])
            .1
            .lines()
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .any(|f| f[0] != task_id && f.get(2) != Some(&"excluded"))
            || c.nested(&root, &["state", "session-commits"]).0 == 0);

    let mut depends_on = String::new();
    let mut owed = String::new();
    if kind == "execution" && ns.join("state/BACKLOG_STEPS.json").is_file() {
        let deps = c.nested(&c.cwd, &["state", "deps-check", &task_id]);
        if deps.0 != 0 {
            return die(format!(
                "dependency of {task_id} is unresolved, so no execution prompt is due yet"
            ));
        }
        let rows: Vec<Vec<&str>> = deps
            .1
            .lines()
            .map(|l| l.splitn(4, '\t').collect::<Vec<_>>())
            .filter(|r| !r[0].is_empty())
            .collect();
        depends_on = rows
            .iter()
            .map(|r| format!("{}: {}", r[0], r.get(1).unwrap_or(&"")))
            .collect::<Vec<_>>()
            .join(", ");
        owed = rows
            .iter()
            .filter(|r| r.get(2) == Some(&"owed"))
            .map(|r| {
                format!(
                    "{} ({}) leaves unverified: {}",
                    r[0],
                    r[1],
                    r.get(3).unwrap_or(&"")
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
    }

    let mut plan_base = String::new();
    if plan_first && ns.join("state/BACKLOG_STEPS.json").is_file() {
        let deps = c.nested(&c.cwd, &["state", "deps-check", &task_id]);
        let mut hints = Vec::new();
        for (dep, hash) in deps.1.lines().filter_map(|l| {
            let mut p = l.split('\t');
            Some((p.next()?, p.next()?))
        }) {
            if git(&root, &["merge-base", "--is-ancestor", hash, "HEAD"]).is_some() {
                continue;
            }
            let refs = git(
                &root,
                &[
                    "for-each-ref",
                    "--contains",
                    hash,
                    "--format=%(refname:short)",
                    "refs/heads/radin/",
                ],
            )
            .unwrap_or_default();
            if let Some(b) = refs.lines().next() {
                hints.push(format!("{dep} ({hash}) is on {b}"));
            }
        }
        plan_base = hints.join("; ");
    }

    let mut stale_plan = String::new();
    let head_file = ns.join(format!("plans/{task_id}.head"));
    if kind == "execution" {
        if let Ok(base) = fs::read_to_string(&head_file) {
            let base = chomp(&base);
            if git(&root, &["cat-file", "-e", &format!("{base}^{{commit}}")]).is_some() {
                let files = c.nested(&root, &["backlog", "files", &task_id]);
                let plan_files: Vec<&str> = if files.0 == 0 {
                    files.1.lines().collect()
                } else {
                    vec![]
                };
                let changed =
                    git(&root, &["diff", "--name-only", base, "HEAD"]).unwrap_or_default();
                let hit: Vec<&str> = changed.lines().filter(|l| plan_files.contains(l)).collect();
                if !hit.is_empty() {
                    let range = format!("{base}..HEAD");
                    let mut a = vec!["log", "--format=%h %s", &range, "--"];
                    a.extend(&hit);
                    let commits = git(&root, &a)
                        .unwrap_or_default()
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .collect::<Vec<_>>()
                        .join("; ");
                    if !commits.is_empty() {
                        stale_plan = format!("{commits} | files: {}", hit.join(", "));
                    }
                }
            }
        }
    }

    let task_dir = if kind == "debug" {
        let o = c.nested(&c.cwd, &["state", "task-dir", &task_id]);
        if o.0 != 0 {
            return Err(o);
        }
        chomp(&o.1).to_string()
    } else {
        String::new()
    };

    let mut active = format!(" CAT_{category} ");
    let claims = fs::metadata(ns.join(format!("state/stash-claims/{task_id}")));
    for (on, name) in [
        (!plan_paths.is_empty(), "PLAN_PATHS"),
        (plan_first, "PLAN_FIRST"),
        (plan_paths.is_empty() && !plan_first, "NO_PLAN"),
        (can_split, "CAN_SPLIT"),
        (shared_checks, "SHARED_CHECKS"),
        (!plan_base.is_empty(), "PLAN_BASE"),
        (!skills.is_empty(), "SKILLS"),
        (!acceptance.is_empty(), "ACCEPTANCE"),
        (!facts.is_empty(), "FACTS"),
        (!location.is_empty(), "LOCATION"),
        (!epic.is_empty(), "EPIC_CONTEXT"),
        (!depends_on.is_empty(), "DEPENDS_ON"),
        (!owed.is_empty(), "OWED"),
        (!stale_plan.is_empty(), "STALE_PLAN"),
        (claims.is_ok_and(|m| m.len() > 0), "STASH_BASE"),
        (!depends_on.is_empty() || !stale_plan.is_empty(), "DRIFT"),
    ] {
        if on {
            active = format!("{active} {name} ");
        }
    }
    body = strip_guards(&body, &active);

    let or_none = |s: &str| {
        if s.is_empty() {
            "none".to_string()
        } else {
            s.to_string()
        }
    };
    let ns_str = ns.to_string_lossy();
    for (token, value) in [
        ("LEAF_CONTRACT", leaf.as_str()),
        ("COMMENT_RULE", &comment),
        ("TEST_RULE", &test),
        ("EXPLORE_RULE", &explore),
        ("OPEN_DECISIONS_RULE", &open),
        ("COMPLEXITY_RULE", &complexity),
        ("PLANNING_RULE", &planning),
        ("RISK_RULE", &risk),
        ("NAMESPACE_DIR", &ns_str),
        ("TASK_FILE", &task_file),
        ("TASK_DIR", &task_dir),
        ("TASK_ID", &task_id),
        ("PLAN_BASE_HINT", &plan_base),
        ("PLAN_PATHS", &or_none(&plan_paths)),
        ("DEPENDS_ON", &or_none(&depends_on)),
        ("OWED", &owed),
        ("STALE_PLAN", &or_none(&stale_plan)),
        ("SKILLS", &or_none(&skills)),
        ("CATEGORY", &category),
        ("ACCEPTANCE", &acceptance),
        ("FACTS", &facts),
        ("LOCATION", &location),
    ] {
        sub(&mut body, token, value);
    }
    match kind {
        "debug" => sub(&mut body, "FAILURE", extra),
        "factfind" => sub(&mut body, "QUESTION", extra),
        _ => {}
    }
    sub(&mut body, "EPIC_CONTEXT", &epic);
    sub(&mut body, "TASK_BODY", &task_body);

    let out = write_prompt(&ns, &format!("{task_id}-{kind}.md"), &body)?;
    Ok(d.print(&agent_name(kind, &task_id), &out))
}
