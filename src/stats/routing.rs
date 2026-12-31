use super::repos::{median, RepoOutcome};
use super::transcripts::Leaf;
use super::{f0, f1, row, Rows};
use crate::prompt::agent_name;
use crate::Ctx;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// What picked the model of a landed task. Rows from before `planning` was stored cannot tell a
/// flagged task from an unsized one.
fn route(t: &Value) -> String {
    let s = |k: &str| t[k].as_str().unwrap_or("");
    if !s("plan").is_empty() {
        "plan file".into()
    } else if s("planning") == "needed" {
        "flagged".into()
    } else if !s("complexity").is_empty() {
        s("complexity").into()
    } else if t.get("planning").is_some() {
        "unsized".into()
    } else {
        "unrecorded".into()
    }
}

/// Models and usage per task from the journal, which outlives the transcripts.
fn journal_leaves(journal: &str) -> HashMap<String, Leaf> {
    let mut out: HashMap<String, Leaf> = HashMap::new();
    for l in journal.lines() {
        if !l.contains("\"dispatch\"") && !l.contains("\"usage\"") {
            continue;
        }
        let Ok(j) = serde_json::from_str::<Value>(l) else {
            continue;
        };
        let s = |k: &str| j[k].as_str().unwrap_or("");
        let leaf = out.entry(s("id").into()).or_default();
        match s("event") {
            "dispatch" => leaf.models.push(s("detail").into()),
            "usage" => {
                let n: Vec<u64> = s("detail")
                    .split(' ')
                    .skip(1)
                    .filter_map(|x| x.parse().ok())
                    .collect();
                if let [tokens, _, ms] = n[..] {
                    leaf.tokens += tokens;
                    leaf.ms += ms;
                }
            }
            _ => {}
        }
    }
    out
}

#[derive(Default)]
struct Group {
    tasks: u64,
    retried: u64,
    debugged: u64,
    refixed: u64,
    small: u64,
    files: Vec<usize>,
    models: BTreeMap<String, u64>,
    billed: u64,
    tokens: u64,
    ms: u64,
}

pub(super) fn routing_rows(
    c: &Ctx,
    repos: &[RepoOutcome],
    leaves: &HashMap<String, Leaf>,
    since: &str,
) -> Rows {
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    for repo in repos {
        let done = c.nested(&repo.dir, &["state", "completed-list", "--json"]);
        let journal = c.nested(&repo.dir, &["state", "journal-tail", "1000000"]);
        let old = journal_leaves(if journal.0 == 0 { &journal.1 } else { "" });
        for t in done
            .1
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        {
            let s = |k: &str| t[k].as_str().unwrap_or("");
            if !since.is_empty() && s("ts") < since {
                continue;
            }
            let g = groups.entry(route(&t)).or_default();
            g.tasks += 1;
            g.retried += u64::from(t["attempts"].as_u64().unwrap_or(0) > 1);
            g.debugged += u64::from(t["debugged"].as_u64().unwrap_or(0) > 0);
            if let Some(Some(f)) = repo.tasks.get(s("commit")) {
                g.refixed += u64::from(f.refixed);
                g.small += u64::from((1..=2).contains(&f.files));
                g.files.push(f.files);
            }
            let id = s("id");
            let logged = old.get(id);
            let seen: Vec<&Leaf> = ["execution", "debug"]
                .iter()
                .filter_map(|k| leaves.get(&agent_name(k, id)))
                .collect();
            let models = logged
                .map(|l| &l.models)
                .filter(|m| !m.is_empty())
                .or_else(|| leaves.get(&agent_name("execution", id)).map(|l| &l.models));
            for m in models.into_iter().flatten() {
                *g.models.entry(m.clone()).or_default() += 1;
            }
            let sum = |v: &[&Leaf]| v.iter().fold((0, 0), |a, l| (a.0 + l.tokens, a.1 + l.ms));
            let (tokens, ms) = match sum(&seen) {
                (0, _) => logged.map_or((0, 0), |l| (l.tokens, l.ms)),
                x => x,
            };
            g.billed += u64::from(tokens > 0);
            g.tokens += tokens;
            g.ms += ms;
        }
    }
    let all: u64 = groups.values().map(|g| g.tasks).sum();
    let pct = |a: u64, b: usize| match b {
        0 => "-".into(),
        _ => f0(100.0 * a as f64 / b as f64),
    };
    let mut rows = vec![row([
        "route",
        "tasks",
        "share%",
        "models",
        "retried%",
        "debug%",
        "refixed%",
        "median-files",
        "1-2-files%",
        "tokens/task",
        "min/task",
    ])];
    for (name, mut g) in groups {
        let (n, on_git) = (g.tasks as usize, g.files.len());
        let models: Vec<String> = g.models.iter().map(|(m, k)| format!("{m}={k}")).collect();
        let per_task = |x: f64, show: fn(f64) -> String| match g.billed {
            0 => "-".into(),
            b => show(x / b as f64),
        };
        rows.push(vec![
            name,
            g.tasks.to_string(),
            pct(g.tasks, all as usize),
            if models.is_empty() {
                "-".into()
            } else {
                models.join(" ")
            },
            pct(g.retried, n),
            pct(g.debugged, n),
            pct(g.refixed, on_git),
            median(&mut g.files).map_or("-".into(), |m| m.to_string()),
            pct(g.small, on_git),
            per_task(g.tokens as f64, f0),
            per_task(g.ms as f64 / 60000.0, f1),
        ]);
    }
    rows
}
