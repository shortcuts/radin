use super::git::ok;
use super::land::drop_branch;
use super::park::{conflicted, merge_in_progress};
use super::store::{deps_csv, get, num, read_lines};
use super::{arg, die, mkdir, write, S};
use crate::backlog::{Fail, Io, R};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;

pub(super) const FALLBACK_EPIC: &str = "maintenance";
/// Its tasks edit only prose, so they stack on one lane instead of splitting into tracks.
const DOCS_EPIC: &str = "docs";

#[derive(Clone)]
pub struct Task {
    pub id: String,
    pub epic: String,
    pub order: u64,
    pub status: String,
    pub deps: Vec<String>,
}

/// Epic -> the epics it waits for, reduced to epics that are in the run.
type Deps = BTreeMap<String, BTreeSet<String>>;

fn epics_of(tasks: &[Task]) -> BTreeSet<String> {
    tasks.iter().map(|t| t.epic.clone()).collect()
}

/// The epic of a lane: `world-render.2` is track 2 of `world-render`. An epic is a slug, so it holds no `.`.
pub fn lane_epic(lane: &str) -> &str {
    lane.split('.').next().unwrap_or(lane)
}

/// `(id, lane)` for every open task of an epic that splits into tracks. A track is one group of open
/// tasks linked by dependencies inside the epic; the epic's own name is left to its integration branch.
fn tracks(tasks: &[Task], done: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
    let open: Vec<&Task> = tasks.iter().filter(|t| !done(&t.id)).collect();
    let mut by_epic: BTreeMap<&str, Vec<Vec<&Task>>> = BTreeMap::new();
    for g in groups(&open) {
        by_epic.entry(g[0].epic.as_str()).or_default().push(g);
    }
    let mut out = Vec::new();
    for (epic, gs) in by_epic
        .into_iter()
        .filter(|(e, gs)| gs.len() > 1 && *e != DOCS_EPIC)
    {
        for (n, g) in gs.iter().enumerate() {
            out.extend(
                g.iter()
                    .map(|t| (t.id.clone(), format!("{epic}.{}", n + 1))),
            );
        }
    }
    out
}

/// Groups of tasks linked by dependencies inside one epic, lowest order first. A task that needs two
/// groups starts its own, so the task that closes several slices leaves them parallel.
fn groups<'t>(open: &[&'t Task]) -> Vec<Vec<&'t Task>> {
    let deps: Vec<Vec<usize>> = open
        .iter()
        .map(|t| {
            (0..open.len())
                .filter(|&j| open[j].epic == t.epic && t.deps.contains(&open[j].id))
                .collect()
        })
        .collect();
    let mut group: Vec<Option<usize>> = vec![None; open.len()];
    // Group -> every group it waits for.
    let mut waits: Vec<BTreeSet<usize>> = Vec::new();
    while let Some(i) = (0..open.len())
        .find(|&i| group[i].is_none() && deps[i].iter().all(|&j| group[j].is_some()))
        // The backlog rejects a cycle; a stale one must not hang the run.
        .or_else(|| group.iter().position(Option::is_none))
    {
        let need: BTreeSet<usize> = deps[i].iter().filter_map(|&j| group[j]).collect();
        let last = need
            .iter()
            .copied()
            .find(|g| need.iter().all(|n| n == g || waits[*g].contains(n)));
        group[i] = last.or_else(|| {
            let mut all = need.clone();
            for g in &need {
                all.extend(waits[*g].iter().copied());
            }
            waits.push(all);
            Some(waits.len() - 1)
        });
    }
    let mut gs: Vec<Vec<&Task>> = vec![Vec::new(); waits.len()];
    for (i, t) in open.iter().enumerate() {
        if let Some(g) = group[i] {
            gs[g].push(t);
        }
    }
    gs.sort_by_key(|g| g.iter().map(|t| t.order).min());
    gs
}

/// `(id, lane)` for each open task of a track whose open tasks form two groups or more, on new tracks past `top`.
fn resplit_pairs(
    lane: &str,
    tasks: &[Task],
    done: &dyn Fn(&str) -> bool,
    top: u32,
) -> Vec<(String, String)> {
    let open: Vec<&Task> = tasks
        .iter()
        .filter(|t| t.epic == lane && !done(&t.id))
        .collect();
    let gs = groups(&open);
    if gs.len() < 2 || open.iter().any(|t| t.status == "in_progress") {
        return Vec::new();
    }
    let epic = lane_epic(lane);
    gs.iter()
        .enumerate()
        .flat_map(|(n, g)| {
            g.iter()
                .map(move |t| (t.id.clone(), format!("{epic}.{}", top + 1 + n as u32)))
        })
        .collect()
}

/// Moves a track's open tasks to new tracks once the dependency they shared is done, so the track
/// merges that dependency and the groups run in parallel lanes from the epic branch.
pub(super) fn resplit(s: &S, lane: &str) -> Result<(), Fail> {
    if lane_epic(lane) == lane {
        return Ok(());
    }
    retrack(s, lane, &[])
}

/// Moves the open tasks of a split task's lane and its new `slices` to tracks that run beside each
/// other. No leaf is out in `main` mode when a task reports, so the run can change to lanes there.
pub(super) fn spread(s: &S, lane: &str, slices: &[String]) -> Result<(), Fail> {
    retrack(s, lane, slices)?;
    if !s.exists("lane-mode") || s.lane_mode() == "lanes" {
        return Ok(());
    }
    // The lane worked on the base itself, so it has nothing to merge.
    if s.exists(&format!("lanes/{lane}")) {
        write(s, &format!("lanes/{lane}"), "done\n");
    }
    let r = Run::load(s)?;
    if mode(s.session_parallel(), s.lane_cap()?, &r.tasks, &r.deps) == "lanes" {
        write(s, "lane-mode", "lanes\n");
        s.journal("lane-mode", "", "lanes: a split made parallel work");
    }
    Ok(())
}

fn retrack(s: &S, lane: &str, joined: &[String]) -> Result<(), Fail> {
    let epic = lane_epic(lane);
    let mut r = Run::load(s)?;
    for t in r.tasks.iter_mut().filter(|t| joined.contains(&t.id)) {
        t.epic = lane.to_string();
    }
    let text = s.read("tracks");
    let marked = s.files_in("lanes").into_iter().map(|(l, _)| l);
    let top = text
        .lines()
        .filter_map(|l| l.split_once('\t').map(|(_, l)| l.to_string()))
        .chain(marked)
        .filter_map(|l| {
            let (e, n) = l.split_once('.')?;
            (e == epic).then(|| n.parse::<u32>().ok()).flatten()
        })
        .max()
        .unwrap_or(0);
    let pairs = resplit_pairs(lane, &r.tasks, &r.done(), top);
    if pairs.is_empty() {
        return Ok(());
    }
    let moved: BTreeSet<&str> = pairs.iter().map(|(id, _)| id.as_str()).collect();
    let mut out: String = text
        .lines()
        .filter(|l| !moved.contains(l.split('\t').next().unwrap_or("")))
        .map(|l| format!("{l}\n"))
        .collect();
    let mut lanes: Vec<&str> = Vec::new();
    for (id, l) in &pairs {
        let _ = writeln!(out, "{id}\t{l}");
        if !lanes.contains(&l.as_str()) {
            lanes.push(l);
        }
    }
    write(s, "tracks", &out);
    s.journal("lane-split", "", &format!("{lane}: {}", lanes.join(",")));
    Ok(())
}

/// Edges come from `epic-set-deps` and from any single task dependency between two run epics.
fn epic_deps(tasks: &[Task], declared: &[(String, String)]) -> Deps {
    let run = epics_of(tasks);
    let mut d: Deps = run.iter().map(|e| (e.clone(), BTreeSet::new())).collect();
    let mut add = |b: &str, a: &str| {
        if a != b && run.contains(a) && run.contains(b) {
            d.entry(b.to_string()).or_default().insert(a.to_string());
        }
    };
    for (b, a) in declared {
        add(b, a);
    }
    let epic_of: HashMap<&str, &str> = tasks
        .iter()
        .map(|t| (t.id.as_str(), t.epic.as_str()))
        .collect();
    for t in tasks {
        for dep in &t.deps {
            if let Some(a) = epic_of.get(dep.as_str()) {
                add(&t.epic, a);
            }
        }
    }
    d
}

fn reaches(d: &Deps, from: &str, to: &str) -> bool {
    let (mut seen, mut stack) = (BTreeSet::new(), vec![from.to_string()]);
    while let Some(e) = stack.pop() {
        for n in d.get(&e).into_iter().flatten() {
            if n == to {
                return true;
            }
            if seen.insert(n.clone()) {
                stack.push(n.clone());
            }
        }
    }
    false
}

/// The shortest chain of epic waits that returns to its start, as a message naming each edge's cause.
fn cycle_message(tasks: &[Task], d: &Deps) -> Option<String> {
    let start = d.keys().find(|e| reaches(d, e, e))?;
    let mut parent: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue = std::collections::VecDeque::from([start.as_str()]);
    let last = 'bfs: loop {
        let e = queue.pop_front()?;
        for n in &d[e] {
            if n == start {
                break 'bfs e;
            }
            if parent.insert(n, e).is_none() {
                queue.push_back(n);
            }
        }
    };
    let mut chain = vec![last];
    while let Some(p) = parent.get(chain[chain.len() - 1]) {
        chain.push(p);
    }
    chain.reverse();
    let epic_of: HashMap<&str, &str> = tasks
        .iter()
        .map(|t| (t.id.as_str(), t.epic.as_str()))
        .collect();
    let mut edges = Vec::new();
    for (i, waiter) in chain.iter().enumerate() {
        let target = chain.get(i + 1).copied().unwrap_or(start.as_str());
        let cause = tasks
            .iter()
            .filter(|t| t.epic == *waiter)
            .flat_map(|t| t.deps.iter().map(move |dep| (t, dep)))
            .find(|(_, dep)| epic_of.get(dep.as_str()) == Some(&target))
            .map_or("declared by epic-set-deps".to_string(), |(t, dep)| {
                format!("task {} depends on {dep}", t.id)
            });
        edges.push(format!("{waiter} waits for {target} ({cause})"));
    }
    Some(format!("epic dependency cycle: {}", edges.join("; ")))
}

/// `lanes` when two run epics can ever run at once, else `main`.
fn mode(parallel: bool, cap: u64, tasks: &[Task], d: &Deps) -> &'static str {
    let run: Vec<String> = epics_of(tasks).into_iter().collect();
    let free_pair = run.iter().enumerate().any(|(i, a)| {
        run[i + 1..]
            .iter()
            .any(|b| !reaches(d, a, b) && !reaches(d, b, a))
    });
    if parallel && cap >= 2 && free_pair {
        "lanes"
    } else {
        "main"
    }
}

/// A pending task whose dependencies inside its own epic are completed or excluded.
fn ready(t: &Task, tasks: &[Task], done: &dyn Fn(&str) -> bool) -> bool {
    t.status == "pending"
        && t.deps
            .iter()
            .all(|dep| match tasks.iter().find(|x| &x.id == dep) {
                Some(x) if x.epic != t.epic => true,
                Some(x) if x.status == "excluded" => true,
                _ => done(dep),
            })
}

/// Lowest `order` of an epic's ready tasks.
fn first_ready(epic: &str, tasks: &[Task], done: &dyn Fn(&str) -> bool) -> Option<u64> {
    tasks
        .iter()
        .filter(|t| t.epic == epic && ready(t, tasks, done))
        .map(|t| t.order)
        .min()
}

/// Run epics, lowest ready order first; epics with no ready task follow by their lowest order.
fn ordered(tasks: &[Task], done: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut v: Vec<(u64, u64, String)> = epics_of(tasks)
        .into_iter()
        .map(|e| {
            let any = tasks.iter().filter(|t| t.epic == e).map(|t| t.order).min();
            (
                first_ready(&e, tasks, done).unwrap_or(u64::MAX),
                any.unwrap_or(u64::MAX),
                e,
            )
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, _, e)| e).collect()
}

/// Epics that could start now: not started, every dependency epic done, one ready task or more.
fn candidates(
    tasks: &[Task],
    d: &Deps,
    state: &dyn Fn(&str) -> &'static str,
    done: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    ordered(tasks, done)
        .into_iter()
        .filter(|e| state(e) == "waiting")
        .filter(|e| d[e].iter().all(|a| state(a) == "done"))
        .filter(|e| first_ready(e, tasks, done).is_some())
        .collect()
}

#[derive(Debug, PartialEq)]
enum Next {
    Nothing,
    Start(String),
    Check(Vec<String>),
}

/// `busy` counts the running lanes that can use a slot now.
fn next(mode: &str, limit: usize, busy: usize, running: &[String], cands: &[String]) -> Next {
    if busy >= limit || cands.is_empty() {
        return Next::Nothing;
    }
    match cands
        .iter()
        .find(|c| mode == "main" || running.is_empty() || c.starts_with("hotfix-"))
    {
        Some(c) => Next::Start(c.clone()),
        None => Next::Check(cands.to_vec()),
    }
}

struct Run<'a, 'b> {
    s: &'a S<'b>,
    tasks: Vec<Task>,
    deps: Deps,
}

impl<'a, 'b> Run<'a, 'b> {
    fn load(s: &'a S<'b>) -> Result<Self, Fail> {
        if !s.state.is_dir() {
            return Err(die(format!("no state dir: {}", s.state.display())));
        }
        if !s.steps.is_file() {
            return Err(die(format!("no state file: {}", s.steps.display())));
        }
        let epics = epic_map(s)?;
        let tasks: Vec<Task> = read_lines(&s.steps)
            .iter()
            .filter(|l| get(l, "status") != "excluded")
            .map(|l| {
                let id = get(l, "id");
                Task {
                    epic: epics
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| FALLBACK_EPIC.into()),
                    order: num(l, "order"),
                    status: get(l, "status"),
                    deps: deps_csv(l)
                        .split(',')
                        .filter(|d| !d.is_empty())
                        .map(String::from)
                        .collect(),
                    id,
                }
            })
            .collect();
        let mut declared = Vec::new();
        for l in backlog(s, &["epics", "--deps"])?.lines() {
            let (b, csv) = l.split_once('\t').unwrap_or((l, ""));
            for a in csv.split(',').filter(|a| !a.is_empty()) {
                declared.push((b.to_string(), a.to_string()));
            }
        }
        let deps = epic_deps(&tasks, &declared);
        Ok(Run { s, tasks, deps })
    }

    fn lane_state(&self, epic: &str) -> &'static str {
        match self.s.read(&format!("lanes/{epic}")).trim() {
            "running" => "running",
            "done" if !self.reopens(epic) => "done",
            _ => "waiting",
        }
    }

    /// A lane that ended while its last task waited on another lane starts again once that task is
    /// ready. After a teardown nothing starts.
    fn reopens(&self, epic: &str) -> bool {
        !self.s.exists("teardown") && first_ready(epic, &self.tasks, &self.done()).is_some()
    }

    fn done(&self) -> impl Fn(&str) -> bool + '_ {
        |id| self.s.completed_get(id).is_some()
    }

    fn running(&self) -> Vec<String> {
        self.deps
            .keys()
            .filter(|e| self.lane_state(e) == "running")
            .cloned()
            .collect()
    }

    fn limit(&self, mode: &str) -> Result<usize, Fail> {
        Ok(if mode == "lanes" {
            self.s.lane_cap()? as usize
        } else {
            1
        })
    }

    /// One `wait\t<epic>\t<reason>` line per epic that has not started.
    fn write_waiting(&self, io: &mut Io) {
        let done = self.done();
        for (e, deps) in &self.deps {
            if self.lane_state(e) != "waiting" {
                continue;
            }
            let reason = match deps.iter().find(|a| self.lane_state(a) != "done") {
                Some(a) => format!("waits for epic {a} ({})", self.lane_state(a)),
                None if first_ready(e, &self.tasks, &done).is_none() => "no ready task".into(),
                None => continue,
            };
            let _ = writeln!(io.out, "wait\t{e}\t{reason}");
        }
    }

    fn count(&self, epic: &str) -> usize {
        self.tasks
            .iter()
            .filter(|t| t.epic == epic || lane_epic(&t.epic) == epic)
            .count()
    }
}

fn backlog(s: &S, args: &[&str]) -> Result<String, Fail> {
    let (code, out, err) = s.bl(args, "");
    if code == 0 {
        Ok(out)
    } else {
        Err(die(format!("backlog {} failed: {}", args[0], err.trim())))
    }
}

/// Task id -> epic from one `backlog list`; an id the list lacks is `maintenance` at the caller.
fn index_epics(s: &S) -> Result<HashMap<String, String>, Fail> {
    Ok(backlog(s, &["list", "--order", "created"])?
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            let epic = crate::backlog::epic_of(f.get(3)?);
            Some((
                f[0].to_string(),
                if epic.is_empty() {
                    FALLBACK_EPIC.into()
                } else {
                    epic
                },
            ))
        })
        .collect())
}

/// Task id -> its lane in the current run: the epic, or its track or hotfix lane.
pub fn epic_map(s: &S) -> Result<HashMap<String, String>, Fail> {
    let mut map = index_epics(s)?;
    for (id, _) in s.files_in("hotfix") {
        map.insert(id.clone(), format!("hotfix-{id}"));
    }
    // A task moved to another epic since lanes-init leaves its track.
    let mut last: HashMap<String, u32> = HashMap::new();
    for l in s.read("tracks").lines() {
        if let Some((id, lane)) = l.split_once('\t') {
            let (epic, n) = lane.split_once('.').unwrap_or((lane, ""));
            let top = last.entry(epic.to_string()).or_default();
            *top = (*top).max(n.parse().unwrap_or(0));
            if let Some(e) = map.get_mut(id).filter(|e| e.as_str() == epic) {
                *e = lane.to_string();
            }
        }
    }
    // A task that joins a split epic mid-run takes a new track: the epic's own lane only merges.
    for e in map.values_mut() {
        if let Some(n) = last.get(e.as_str()) {
            *e = format!("{e}.{}", n + 1);
        }
    }
    Ok(map)
}

/// Rounds a batch needs when every task takes one round: each round, each lane whose waits are over
/// runs its next ready task, up to `cap` lanes.
fn rounds(tasks: &[Task], cap: usize) -> usize {
    let mut open: Vec<Task> = tasks.to_vec();
    let mut n = 0;
    while !open.is_empty() {
        let left: BTreeSet<String> = open.iter().map(|t| t.id.clone()).collect();
        // Off the run and not open: finished before, so a dependency on it is met.
        let done = |id: &str| !left.contains(id);
        let lane: HashMap<String, String> = tracks(&open, &done).into_iter().collect();
        let now: Vec<Task> = open
            .iter()
            .map(|t| Task {
                epic: lane.get(&t.id).unwrap_or(&t.epic).clone(),
                ..t.clone()
            })
            .collect();
        let deps = epic_deps(&now, &[]);
        let picked: BTreeSet<String> = ordered(&now, &done)
            .into_iter()
            .filter(|e| deps[e].is_empty())
            .filter_map(|e| {
                now.iter()
                    .filter(|t| t.epic == e && ready(t, &now, &done))
                    .min_by_key(|t| t.order)
            })
            .take(cap.max(1))
            .map(|t| t.id.clone())
            .collect();
        if picked.is_empty() {
            return n + open.len();
        }
        open.retain(|t| !picked.contains(&t.id));
        n += 1;
    }
    n
}

/// The longest run of tasks where each one depends on the one before it.
fn longest_chain(tasks: &[Task]) -> Vec<String> {
    fn end<'t>(
        id: &'t str,
        by_id: &HashMap<&str, &'t Task>,
        memo: &mut HashMap<&'t str, Vec<String>>,
    ) -> Vec<String> {
        if let Some(c) = memo.get(id) {
            return c.clone();
        }
        let mut best = Vec::new();
        for d in &by_id[id].deps {
            if let Some(t) = by_id.get(d.as_str()) {
                let c = end(&t.id, by_id, memo);
                if c.len() > best.len() {
                    best = c;
                }
            }
        }
        best.push(id.to_string());
        memo.insert(id, best.clone());
        best
    }
    let by_id: HashMap<&str, &Task> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut memo = HashMap::new();
    let mut best: Vec<String> = Vec::new();
    for t in tasks {
        let c = end(&t.id, &by_id, &mut memo);
        if c.len() > best.len() {
            best = c;
        }
    }
    best
}

/// How the open backlog would run as a batch, read from the index: it touches no run state.
pub fn lanes_plan(s: &S, io: &mut Io) -> R {
    let epics = index_epics(s)?;
    let tasks: Vec<Task> = backlog(s, &["order", "--steps"])?
        .lines()
        .filter(|l| !l.ends_with("\texcluded"))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let at = |i: usize| f.get(i).copied().unwrap_or("");
            Task {
                id: at(0).into(),
                epic: epics
                    .get(at(0))
                    .cloned()
                    .unwrap_or_else(|| FALLBACK_EPIC.into()),
                order: at(1).parse().unwrap_or(0),
                status: "pending".into(),
                deps: at(2)
                    .split(',')
                    .filter(|d| !d.is_empty())
                    .map(String::from)
                    .collect(),
            }
        })
        .collect();
    if tasks.is_empty() {
        return Ok(1);
    }
    let cap = s.lane_cap()? as usize;
    let _ = writeln!(
        io.out,
        "tasks\t{}\ncap\t{cap}\nrounds\t{}\nbest\t{}\nchain\t{}",
        tasks.len(),
        rounds(&tasks, cap),
        tasks.len().div_ceil(cap.max(1)),
        longest_chain(&tasks).join(" > ")
    );
    Ok(0)
}

/// Epic names on the backlog.
pub(super) fn lane_names(s: &S) -> Result<Vec<String>, Fail> {
    Ok(backlog(s, &["epics"])?.lines().map(String::from).collect())
}

/// True when `radin/<name>` is a lane branch rather than a legacy task branch.
pub(super) fn is_lane(s: &S, names: &[String], name: &str) -> bool {
    name.starts_with("hotfix-")
        || name == FALLBACK_EPIC
        || names.iter().any(|n| n == lane_epic(name))
        || s.exists(&format!("lanes/{name}"))
}

pub fn task_epic(s: &S, id: &str) -> Result<String, Fail> {
    Ok(epic_map(s)?
        .remove(id)
        .unwrap_or_else(|| FALLBACK_EPIC.into()))
}

fn lane_lines(r: &Run, io: &mut Io, order: &[String]) {
    for e in order {
        let _ = writeln!(io.out, "lane\t{e}\t{}\t{}", r.lane_state(e), r.count(e));
    }
}

pub fn lanes_init(s: &S, io: &mut Io) -> R {
    for dir in ["gate", "hotfix"] {
        for (_, p) in s.files_in(dir) {
            let _ = std::fs::remove_file(p);
        }
    }
    s.rm("tracks");
    let r = Run::load(s)?;
    if r.tasks.is_empty() {
        return Err(die("no tasks in the run"));
    }
    if let Some(t) = r
        .tasks
        .iter()
        .find(|t| t.epic == "wip" || t.epic.starts_with("hotfix-"))
    {
        return Err(die(format!("epic {} is reserved", t.epic)));
    }
    if let Some(msg) = cycle_message(&r.tasks, &r.deps) {
        return Err(die(msg));
    }
    // Recorded once per run: a task added later must not rename a running track.
    let split = tracks(&r.tasks, &r.done());
    if !split.is_empty() {
        let lines: String = split.iter().map(|(id, l)| format!("{id}\t{l}\n")).collect();
        write(s, "tracks", &lines);
    }
    let r = Run::load(s)?;
    let cap = s.lane_cap()?;
    let m = mode(s.session_parallel(), cap, &r.tasks, &r.deps);
    for (_, p) in s.files_in("lanes") {
        let _ = std::fs::remove_file(p);
    }
    for (_, p) in s.files_in("lane-base") {
        let _ = std::fs::remove_file(p);
    }
    s.rm("merge-queue");
    mkdir(s, "lanes");
    write(s, "lane-mode", &format!("{m}\n"));
    let order = ordered(&r.tasks, &r.done());
    let _ = writeln!(io.out, "mode\t{m}\ncap\t{cap}");
    lane_lines(&r, io, &order);
    s.journal(
        "lanes-init",
        "",
        &format!("mode={m} cap={cap} epics={}", order.join(",")),
    );
    Ok(0)
}

/// The running lane that holds the commit of a done dependency which the base still lacks. A done
/// task leaves the run at its lane commit, so no lane edge shows this wait.
fn unmerged(s: &S, t: &Task) -> Option<String> {
    let hashes: Vec<String> = t.deps.iter().filter_map(|d| s.completed_get(d)).collect();
    if hashes.is_empty() || s.lane_mode() != "lanes" {
        return None;
    }
    let base = s.resolve_base();
    s.files_in("lanes").into_iter().find_map(|(lane, _)| {
        let branch = format!("radin/{lane}");
        let on = |h: &str, b: &str| s.git_ok(&["merge-base", "--is-ancestor", h, b]);
        (s.read(&format!("lanes/{lane}")).trim() == "running"
            && s.branch_exists(&branch)
            && hashes.iter().any(|h| on(h, &branch) && !on(h, &base)))
        .then_some(lane)
    })
}

/// Marks a lane running unless it already is, so the work of its claimed task gets queued.
pub(super) fn start(s: &S, lane: &str) {
    let rel = format!("lanes/{lane}");
    if s.read(&rel).trim() != "running" {
        mkdir(s, "lanes");
        write(s, &rel, "running\n");
        s.journal("lane-start", "", lane);
    }
}

pub fn lane_next(s: &S, a: &[String], io: &mut Io) -> R {
    if !a.is_empty() {
        return Err(die("usage: lane-next"));
    }
    super::queue::release_ready(s)?;
    let r = Run::load(s)?;
    let running = r.running();
    let m = s.lane_mode();
    let mut cands = candidates(&r.tasks, &r.deps, &|e| r.lane_state(e), &r.done());
    let mut held = Vec::new();
    cands.retain(|e| {
        let on = r
            .tasks
            .iter()
            .filter(|t| t.epic == *e)
            .find_map(|t| super::split::waits_for(s, &t.id).or_else(|| unmerged(s, t)));
        if let Some(on) = &on {
            held.push(format!("wait\t{e}\twaits for lane {on} to merge"));
        }
        on.is_none()
    });
    let start = |e: &str, io: &mut Io| {
        start(s, e);
        let _ = writeln!(io.out, "start\t{e}");
        Ok(0)
    };
    // A lane in the merge queue has no agent until its gate is done, so it holds no slot.
    let queue = super::mergeq::read(s);
    let busy = running
        .iter()
        .filter(|e| !queue.iter().any(|(q, _)| q == *e))
        .count();
    match next(&m, r.limit(&m)?, busy, &running, &cands) {
        Next::Nothing => {
            if cands.is_empty() {
                for l in &held {
                    let _ = writeln!(io.out, "{l}");
                }
                r.write_waiting(io);
            }
            Ok(1)
        }
        Next::Start(e) => start(&e, io),
        Next::Check(c) => {
            let files = lane_files(&r)?;
            let mut held = Vec::new();
            for e in c {
                match shared_file(s, &e, &running, &files) {
                    None => return start(&e, io),
                    Some(why) => held.push((e, why)),
                }
            }
            for (e, why) in held {
                let _ = writeln!(io.out, "wait\t{e}\t{why}");
            }
            Ok(1)
        }
    }
}

/// Prose merges as text, and no build or test compiles it.
pub(super) fn is_doc(path: &str) -> bool {
    [".md", ".mdx", ".rst", ".adoc"]
        .iter()
        .any(|x| path.ends_with(x))
}

/// Files that never reach git.
const UNTRACKED: [&str; 2] = [".env", ".env.example"];

/// Lane -> the files its open tasks name, without docs and the `UNTRACKED` ones.
fn lane_files(r: &Run) -> Result<HashMap<String, BTreeSet<String>>, Fail> {
    let done = r.done();
    let lane_of: HashMap<&str, &str> = r
        .tasks
        .iter()
        .filter(|t| !done(&t.id))
        .map(|t| (t.id.as_str(), t.epic.as_str()))
        .collect();
    let mut out: HashMap<String, BTreeSet<String>> = HashMap::new();
    for l in backlog(r.s, &["named-files"])?.lines() {
        let Some((id, f)) = l.split_once('\t') else {
            continue;
        };
        if is_doc(f) || UNTRACKED.contains(&f.rsplit('/').next().unwrap_or(f)) {
            continue;
        }
        if let Some(lane) = lane_of.get(id) {
            out.entry((*lane).to_string())
                .or_default()
                .insert(f.to_string());
        }
    }
    Ok(out)
}

/// Why `candidate` waits: a file that an open task of it and an open task of a running lane both name.
fn shared_file(
    s: &S,
    candidate: &str,
    running: &[String],
    files: &HashMap<String, BTreeSet<String>>,
) -> Option<String> {
    let none = BTreeSet::new();
    let of = |lane: &str| files.get(lane).unwrap_or(&none);
    // A wrong start costs a merge conflict the merge leaf resolves; an LLM judge cost more per call.
    for r in other_epics(candidate, running) {
        let both: Vec<&str> = of(candidate)
            .intersection(of(&r))
            .map(String::as_str)
            .collect();
        let (verdict, reason) = match both.first() {
            Some(f) => ("no", format!("shares {f} with lane {r}")),
            None => ("yes", "no shared file".to_string()),
        };
        record_judged(s, candidate, &r, verdict, &reason, &both.join(","));
        if verdict == "no" {
            return Some(reason);
        }
    }
    None
}

fn other_epics(candidate: &str, running: &[String]) -> Vec<String> {
    running
        .iter()
        .filter(|r| lane_epic(r) != lane_epic(candidate))
        .cloned()
        .collect()
}

fn record_judged(s: &S, c: &str, r: &str, verdict: &str, reason: &str, evidence: &str) {
    s.telemetry(
        "judged",
        &[
            format!("epic={c}"),
            format!("with={r}"),
            format!("verdict={verdict}"),
            format!("reason={reason}"),
            format!("evidence={evidence}"),
        ],
    );
    s.journal(
        "lane-judge",
        "",
        &format!("{c} vs {r}: {verdict}: {reason}"),
    );
}

/// Why a running lane cannot enter the merge queue yet, or `None`.
pub(super) fn queue_blocker(s: &S, epic: &str) -> Result<Option<String>, Fail> {
    let r = Run::load(s)?;
    if r.lane_state(epic) != "running" {
        return Ok(Some(format!("lane {epic} is not running")));
    }
    if r.tasks
        .iter()
        .any(|t| t.epic == epic && t.status == "in_progress")
    {
        return Ok(Some(format!("lane {epic} has a task in progress")));
    }
    Ok(None)
}

pub fn lane_done(s: &S, a: &[String], io: &mut Io) -> R {
    let e = arg(a, 0);
    if e.is_empty() {
        return Err(die("usage: lane-done <epic>"));
    }
    if s.read(&format!("lanes/{e}")).trim() != "running" {
        return Err(die(format!("lane {e} is not running")));
    }
    if s.lane_mode() == "lanes" {
        if super::mergeq::status(s, e) != "merged" {
            return Err(die(format!("lane {e} has not merged")));
        }
        let gate = super::gate::state_of(s, e);
        if !matches!(gate, "green" | "red") {
            return Err(die(format!("lane {e} gate is {gate}")));
        }
        if let (Some(id), "green") = (e.strip_prefix("hotfix-"), gate) {
            super::gate::close_hotfix(s, id);
        }
        super::mergeq::remove(s, e);
        // The merged task may be the dependency that the lane's next task still shows as open.
        super::queue::release_ready(s)?;
        // A lane merges after each task, so one with a ready task keeps its worktree and runs on.
        // So does one whose next task `task-next <id>` claimed during the gate.
        let r = Run::load(s)?;
        let out = |t: &Task| t.epic == e && t.status == "in_progress";
        if r.reopens(e) || r.tasks.iter().any(out) || super::mergeq::ahead(s, e)? {
            s.journal("lane-merged", "", e);
            return Ok(0);
        }
        let (branch, wt) = (format!("radin/{e}"), s.lane_dir_path(e));
        if wt.is_dir() || s.branch_exists(&branch) {
            drop_branch(s, "", &branch, &wt.to_string_lossy(), io);
        }
    }
    write(s, &format!("lanes/{e}"), "done\n");
    s.journal("lane-done", "", e);
    Ok(0)
}

pub fn lanes_show(s: &S, io: &mut Io) -> R {
    let m = s.lane_mode();
    if !s.exists("lane-mode") {
        let _ = writeln!(io.out, "mode\tmain");
        return Ok(0);
    }
    let r = Run::load(s)?;
    let _ = writeln!(io.out, "mode\t{m}\ncap\t{}", r.limit(&m)?);
    let mut order = ordered(&r.tasks, &r.done());
    order.sort_by_key(|e| r.lane_state(e) == "waiting");
    let mut started: Vec<String> = order
        .iter()
        .filter(|e| r.lane_state(e) != "waiting")
        .cloned()
        .collect();
    started.sort();
    let waiting = order.into_iter().filter(|e| r.lane_state(e) == "waiting");
    lane_lines(
        &r,
        io,
        &started.into_iter().chain(waiting).collect::<Vec<_>>(),
    );
    Ok(0)
}

fn sync_state(s: &S, epic: &str) -> &'static str {
    let dir = s.lane_dir_path(epic);
    let base = s.resolve_base();
    if !dir.is_dir() {
        "none"
    } else if base.is_empty() {
        "unknown"
    } else if merge_in_progress(&dir) {
        if conflicted(&dir) {
            "conflict"
        } else {
            "merging"
        }
    } else if ok(&dir, &["merge-base", "--is-ancestor", &base, "HEAD"]) {
        "current"
    } else {
        "behind"
    }
}

/// One line per running lane: `lane<TAB>epic<TAB>task<TAB>sync<TAB>queue`; nothing in `main` mode.
pub fn lanes_view(s: &S, io: &mut Io) -> R {
    if s.lane_mode() != "lanes" {
        return Ok(0);
    }
    let r = Run::load(s)?;
    let queue = super::mergeq::read(s);
    for e in r.running() {
        let task = r
            .tasks
            .iter()
            .filter(|t| t.epic == e && t.status == "in_progress")
            .min_by_key(|t| t.order)
            .map_or("-", |t| t.id.as_str());
        let pos = match queue.iter().position(|(q, _)| *q == e) {
            Some(i) if queue[i].1 == "queued" => (i + 1).to_string(),
            Some(i) if queue[i].1 == "merged" => "merged".into(),
            _ => "-".into(),
        };
        let _ = writeln!(io.out, "lane\t{e}\t{task}\t{}\t{pos}", sync_state(s, &e));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str, epic: &str, order: u64, deps: &[&str]) -> Task {
        Task {
            id: id.into(),
            epic: epic.into(),
            order,
            status: "pending".into(),
            deps: deps.iter().map(|d| d.to_string()).collect(),
        }
    }

    fn none(_: &str) -> bool {
        false
    }

    fn mode_of(
        parallel: bool,
        cap: u64,
        tasks: &[Task],
        declared: &[(&str, &str)],
    ) -> &'static str {
        let declared: Vec<(String, String)> = declared
            .iter()
            .map(|(b, a)| (b.to_string(), a.to_string()))
            .collect();
        mode(parallel, cap, tasks, &epic_deps(tasks, &declared))
    }

    #[test]
    fn rounds_count_the_waits_that_dependencies_and_the_cap_cause() {
        let chain = [
            t("a", "e", 1, &[]),
            t("b", "e", 2, &["a"]),
            t("c", "e", 3, &["b"]),
        ];
        assert_eq!(rounds(&chain, 4), 3);
        assert_eq!(longest_chain(&chain), ["a", "b", "c"]);
        // One measurement that three tasks wait for, then all three at once.
        let hub = [
            t("m", "e", 1, &[]),
            t("x", "e", 2, &["m"]),
            t("y", "e", 3, &["m"]),
            t("z", "e", 4, &["m"]),
        ];
        assert_eq!(rounds(&hub, 4), 2);
        assert_eq!(rounds(&hub, 2), 3);
        // Three slices and the task that closes them.
        let fan_in = [
            t("x", "e", 1, &[]),
            t("y", "e", 2, &[]),
            t("z", "e", 3, &[]),
            t("close", "e", 4, &["x", "y", "z"]),
        ];
        assert_eq!(rounds(&fan_in, 4), 2);
    }

    #[test]
    fn mode_is_lanes_only_for_two_epics_that_can_run_at_once() {
        let two = [t("a1", "a", 1, &[]), t("b1", "b", 2, &[])];
        assert_eq!(mode_of(true, 2, &two, &[]), "lanes");
        assert_eq!(mode_of(false, 2, &two, &[]), "main");
        assert_eq!(mode_of(true, 1, &two, &[]), "main");
        assert_eq!(mode_of(true, 2, &two, &[("b", "a")]), "main");
        let task_dep = [t("a1", "a", 1, &[]), t("b1", "b", 2, &["a1"])];
        assert_eq!(mode_of(true, 2, &task_dep, &[]), "main");
        assert_eq!(mode_of(true, 2, &[t("a1", "a", 1, &[])], &[]), "main");
        let chain = [
            t("a1", "a", 1, &[]),
            t("b1", "b", 2, &[]),
            t("c1", "c", 3, &[]),
        ];
        assert_eq!(mode_of(true, 2, &chain, &[("b", "a"), ("c", "b")]), "main");
        assert_eq!(mode_of(true, 2, &chain, &[("b", "a")]), "lanes");
    }

    #[test]
    fn a_cycle_names_each_epic_and_the_task_dependency_behind_each_edge() {
        let tasks = [t("a1", "a", 1, &["b1"]), t("b1", "b", 2, &["a1"])];
        let d = epic_deps(&tasks, &[]);
        assert_eq!(
            cycle_message(&tasks, &d).unwrap(),
            "epic dependency cycle: a waits for b (task a1 depends on b1); b waits for a (task b1 depends on a1)"
        );
        let free = [t("a1", "a", 1, &[]), t("b1", "b", 2, &["a1"])];
        assert_eq!(cycle_message(&free, &epic_deps(&free, &[])), None);
    }

    #[test]
    fn tracks_split_an_epic_on_open_in_epic_dependencies_only() {
        let tasks = [
            t("a1", "a", 1, &[]),
            t("a2", "a", 2, &["a1"]),
            t("a3", "a", 3, &["a1"]),
            t("a4", "a", 4, &["b1"]),
            t("b1", "b", 5, &[]),
        ];
        let pairs = |done: &dyn Fn(&str) -> bool| -> Vec<String> {
            tracks(&tasks, done)
                .into_iter()
                .map(|(id, l)| format!("{id}={l}"))
                .collect()
        };
        let all = ["a1=a.1", "a2=a.1", "a3=a.1", "a4=a.2"];
        assert_eq!(pairs(&none), all);
        assert_eq!(
            pairs(&|id: &str| id == "a1"),
            ["a2=a.1", "a3=a.2", "a4=a.3"]
        );
        // `last` waits for `close`, which waits for `x` already, so its edge to `x` splits nothing.
        let fan_in = [
            t("x", "a", 1, &[]),
            t("y", "a", 2, &[]),
            t("close", "a", 3, &["x", "y"]),
            t("last", "a", 4, &["x", "close"]),
        ];
        let lanes: Vec<String> = tracks(&fan_in, &none).into_iter().map(|p| p.1).collect();
        assert_eq!(lanes, ["a.1", "a.2", "a.3", "a.3"]);
    }

    #[test]
    fn a_track_whose_shared_dependency_is_done_splits_into_new_tracks() {
        let tasks = [
            t("hub", "a.3", 1, &[]),
            t("x", "a.3", 2, &["hub"]),
            t("y", "a.3", 3, &["hub"]),
            t("z", "a.3", 4, &["y"]),
            t("o", "a.4", 5, &[]),
        ];
        let hub = |id: &str| id == "hub";
        assert_eq!(
            resplit_pairs("a.3", &tasks, &hub, 8),
            [
                ("x".into(), "a.9".into()),
                ("y".into(), "a.10".into()),
                ("z".into(), "a.10".into())
            ]
        );
        assert!(resplit_pairs("a.3", &tasks, &none, 8).is_empty());
        let mut busy = tasks;
        busy[1].status = "in_progress".into();
        assert!(resplit_pairs("a.3", &busy, &hub, 8).is_empty());
    }

    #[test]
    fn an_epic_outside_the_run_adds_no_edge() {
        let two = [t("a1", "a", 1, &[]), t("b1", "b", 2, &[])];
        assert_eq!(mode_of(true, 2, &two, &[("b", "gone")]), "lanes");
    }

    #[test]
    fn candidates_sort_by_lowest_ready_order_and_skip_started_and_blocked_epics() {
        let tasks = [
            t("a1", "a", 5, &[]),
            t("b1", "b", 2, &[]),
            t("c1", "c", 1, &["c0"]),
            t("c0", "c", 9, &["zz"]),
            t("d1", "d", 3, &[]),
        ];
        let d = epic_deps(&tasks, &[]);
        let st = |e: &str| if e == "d" { "running" } else { "waiting" };
        assert_eq!(candidates(&tasks, &d, &st, &none), ["b", "a"]);
        let done = |id: &str| id == "zz";
        assert_eq!(candidates(&tasks, &d, &st, &done), ["b", "a", "c"]);
    }

    #[test]
    fn a_dependent_epic_waits_until_its_dependency_epic_is_done() {
        let tasks = [t("a1", "a", 5, &[]), t("b1", "b", 1, &["a1"])];
        let d = epic_deps(&tasks, &[]);
        let st = |_: &str| "waiting";
        assert_eq!(candidates(&tasks, &d, &st, &none), ["a"]);
        let st = |e: &str| if e == "a" { "done" } else { "waiting" };
        assert_eq!(candidates(&tasks, &d, &st, &none), ["b"]);
        let tracked = [
            t("a1", "a.1", 5, &[]),
            t("a2", "a.2", 6, &[]),
            t("b1", "b", 1, &["a1"]),
        ];
        let d = epic_deps(&tracked, &[]);
        // A track merges into the base itself, so its dependents need only the track done.
        let st = |e: &str| if e == "a.1" { "done" } else { "waiting" };
        assert_eq!(candidates(&tracked, &d, &st, &none), ["b", "a.2"]);
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn next_starts_the_first_epic_and_checks_files_beside_a_running_lane() {
        let c = names(&["b", "c"]);
        assert_eq!(next("lanes", 2, 0, &[], &c), Next::Start("b".into()));
        let run = names(&["a"]);
        assert_eq!(next("lanes", 2, 1, &run, &c), Next::Check(c.clone()));
        assert_eq!(next("lanes", 1, 1, &run, &c), Next::Nothing);
        let hot = names(&["hotfix-x", "b"]);
        assert_eq!(
            next("lanes", 2, 1, &run, &hot),
            Next::Start("hotfix-x".into())
        );
        assert_eq!(next("lanes", 2, 0, &[], &[]), Next::Nothing);
        assert_eq!(next("main", 1, 0, &[], &c), Next::Start("b".into()));
    }
}
