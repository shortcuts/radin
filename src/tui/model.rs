use super::detail::{self, DetLine};
use super::task::Task;
use std::collections::HashMap;
use std::path::PathBuf;

pub const CATEGORIES: [&str; 4] = ["feat", "fix", "chore", "refactor"];
pub const SPLIT_MIN: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    List,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    /// The order `backlog order` would run the tasks in.
    Run,
    Created,
    Priority,
    Category,
    Title,
}

impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Sort::Run => "run",
            Sort::Created => "created",
            Sort::Priority => "priority",
            Sort::Category => "category",
            Sort::Title => "title",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DetView {
    Body,
    Plan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Row {
    Task(usize),
    Epic(String),
}

#[derive(Clone, Debug)]
pub enum InputThen {
    NewTitle(String),
    Retitle(String),
    /// The filter before the prompt opened, which `esc` restores.
    Search(String),
    NewEpic,
    ConfirmDelete(String),
    /// Task id, then the `set-meta` field the typed values go to.
    Meta(String, String),
    AddPlan(String),
    ConfirmEpicRemove(String),
    ConfirmReconcile,
}

#[derive(Clone, Debug)]
pub enum PickThen {
    Priority(String),
    Deps(String),
    Epic(String),
    MetaField(String),
    MetaValue(String, String),
    EpicDeps(String),
    LaneCap,
}

#[derive(Clone, Debug)]
pub enum Overlay {
    None,
    /// The help overlay, scrolled to this line.
    Help(usize),
    /// The `^p` command palette: the filter text and the highlighted match.
    Palette {
        query: String,
        sel: usize,
    },
    Detail,
    Category,
    Input {
        label: String,
        text: String,
        then: InputThen,
    },
    Pick {
        title: String,
        multi: bool,
        items: Vec<(String, String)>,
        /// Shows only the items it matches; `sel` and `top` count those.
        query: String,
        /// Letters go to `query`, not to the row keys.
        typing: bool,
        marked: Vec<String>,
        sel: usize,
        top: usize,
        then: PickThen,
    },
}

/// One `state steps-list` row: the task's place in the current radin-batch run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub order: String,
    pub status: String,
    pub attempts: String,
    pub note: String,
}

/// One `state completed-list --long` row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoneRow {
    pub id: String,
    pub commit: String,
    pub ts: String,
    pub title: String,
}

/// What the detail pane needs beyond the list load, fetched for the selected row only.
#[derive(Clone, Debug, Default)]
pub struct Extra {
    /// The row it was fetched for: a task id, `epic:<name>` or `done:<id>`.
    pub key: String,
    /// Open decisions of a task, the description of an epic, or `completed-show` lines of a done task.
    pub lines: Vec<String>,
}

struct DetCache {
    key: String,
    view: DetView,
    width: usize,
    lines: Vec<DetLine>,
}

pub struct Model {
    pub tasks: Vec<Task>,
    pub rows: Vec<Row>,
    pub sel: usize,
    pub top: usize,
    pub mode: Mode,
    pub overlay: Overlay,
    pub sort: Sort,
    pub det_view: DetView,
    pub det_top: usize,
    pub session: Option<bool>,
    pub collapsed: Vec<String>,
    pub search: String,
    pub msg: Option<String>,
    pub done: Vec<DoneRow>,
    pub steps: HashMap<String, Step>,
    /// Task id to its place in the execution order, 1 first.
    pub order: HashMap<String, usize>,
    /// Per row: the tree guide drawn before a task's title, and the task it hangs under.
    pub tree: Vec<(String, Option<usize>)>,
    /// Every epic, including one with no task yet, with the csv of epics it depends on.
    pub epics: Vec<(String, String)>,
    pub extra: Extra,
    pub done_sel: usize,
    pub done_top: usize,
    pub now: i64,
    pub ns: PathBuf,
    /// Detail documents built since start; a motion key must not raise it.
    pub det_builds: usize,
    det_row: Option<String>,
    cache: Option<DetCache>,
}

fn prio_num(p: &str) -> i64 {
    let digits: String = p.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

fn cat_index(c: &str) -> usize {
    CATEGORIES
        .iter()
        .position(|k| *k == c)
        .unwrap_or(CATEGORIES.len())
}

impl Model {
    pub fn new(ns: PathBuf, now: i64) -> Model {
        Model {
            tasks: Vec::new(),
            rows: Vec::new(),
            sel: 0,
            top: 0,
            mode: Mode::List,
            overlay: Overlay::None,
            sort: Sort::Run,
            det_view: DetView::Body,
            det_top: 0,
            session: None,
            collapsed: Vec::new(),
            search: String::new(),
            msg: None,
            done: Vec::new(),
            steps: HashMap::new(),
            order: HashMap::new(),
            tree: Vec::new(),
            epics: Vec::new(),
            extra: Extra::default(),
            done_sel: 0,
            done_top: 0,
            now,
            ns,
            det_builds: 0,
            det_row: None,
            cache: None,
        }
    }

    pub fn backlog_dir(&self) -> PathBuf {
        self.ns.join("backlog")
    }

    pub fn set_tasks(&mut self, tasks: Vec<Task>) {
        self.tasks = tasks;
        self.cache = None;
        self.sort_tasks();
        self.build_rows();
    }

    pub fn sort_tasks(&mut self) {
        let by = self.sort;
        self.tasks.sort_by(|a, b| {
            let ord = match by {
                Sort::Created => std::cmp::Ordering::Equal,
                Sort::Run => self
                    .order
                    .get(&a.id)
                    .unwrap_or(&usize::MAX)
                    .cmp(self.order.get(&b.id).unwrap_or(&usize::MAX)),
                Sort::Priority => {
                    let (x, y) = (!a.prio.is_empty(), !b.prio.is_empty());
                    y.cmp(&x).then_with(|| match x {
                        true => prio_num(&b.prio).cmp(&prio_num(&a.prio)),
                        false => std::cmp::Ordering::Equal,
                    })
                }
                Sort::Category => cat_index(&a.cat).cmp(&cat_index(&b.cat)),
                Sort::Title => a
                    .title
                    .to_ascii_lowercase()
                    .cmp(&b.title.to_ascii_lowercase()),
            };
            ord.then(a.ord.cmp(&b.ord))
        });
    }

    /// Ungrouped tasks first, then one collapsible header per epic in name order followed by its children; an empty epic keeps its header, after every epic that holds a task, so `epic-remove` and the description editor can still reach it.
    /// A filter keeps only matching tasks and the epics that hold one, expanded, so every row on screen is a hit.
    pub fn build_rows(&mut self) {
        let filtering = !self.search.trim().is_empty();
        let shown: Vec<bool> = self
            .tasks
            .iter()
            .map(|t| !filtering || self.search_hit(t))
            .collect();
        let mut rows: Vec<Row> = Vec::new();
        let mut tree: Vec<(String, Option<usize>)> = Vec::new();
        let loose: Vec<usize> = (0..self.tasks.len())
            .filter(|&i| shown[i] && self.tasks[i].epic.is_empty())
            .collect();
        for (i, guide, parent) in self.tree_of(&loose, false) {
            rows.push(Row::Task(i));
            tree.push((guide, parent));
        }
        let mut epics: Vec<&str> = self
            .tasks
            .iter()
            .filter(|t| !t.epic.is_empty())
            .map(|t| t.epic.as_str())
            .chain(self.epics.iter().map(|(e, _)| e.as_str()))
            .collect();
        epics.sort_unstable();
        epics.dedup();
        let mut by_epic: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, t) in self.tasks.iter().enumerate() {
            by_epic.entry(&t.epic).or_default().push(i);
        }
        // The first task an epic runs sets its place; an empty epic goes last. A stable sort keeps name order on ties.
        let run = self.sort == Sort::Run;
        epics.sort_by_cached_key(|e| {
            let kids = by_epic.get(e);
            let first = kids
                .iter()
                .flat_map(|k| *k)
                .filter_map(|&i| self.order.get(&self.tasks[i].id))
                .min()
                .filter(|_| run);
            (kids.is_none(), first.copied().unwrap_or(usize::MAX))
        });
        for e in epics {
            let mut kids = by_epic.remove(e).unwrap_or_default();
            kids.retain(|&i| shown[i]);
            if filtering && kids.is_empty() {
                continue;
            }
            rows.push(Row::Epic(e.to_string()));
            tree.push((String::new(), None));
            if filtering || !self.collapsed.iter().any(|c| c == e) {
                for (i, guide, parent) in self.tree_of(&kids, true) {
                    rows.push(Row::Task(i));
                    tree.push((guide, parent));
                }
            }
        }
        self.tree = tree;
        self.rows = rows;
        self.sel = self.sel.min(self.rows.len().saturating_sub(1));
        self.det_row = None;
    }

    /// `kids` in dependency-tree order: a task hangs under the dependency that runs last among the ones in `kids`. A task with no such dependency is a root.
    fn tree_of(&self, kids: &[usize], in_epic: bool) -> Vec<(usize, String, Option<usize>)> {
        let place = |i: usize| self.order.get(&self.tasks[i].id).copied().unwrap_or(0);
        let at: HashMap<&str, usize> = kids
            .iter()
            .map(|&k| (self.tasks[k].id.as_str(), k))
            .collect();
        let mut below: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
        for &k in kids {
            let parent = self.tasks[k]
                .deps
                .split([',', ' '])
                .filter_map(|d| at.get(d).copied())
                .filter(|&p| p != k)
                .max_by_key(|&p| (place(p), p));
            below.entry(parent).or_default().push(k);
        }
        let mut out = Vec::with_capacity(kids.len());
        for r in below.remove(&None).unwrap_or_default() {
            walk(r, None, &mut below, &mut out);
        }
        // What is left hangs under a dependency cycle, which only a hand edit or a merge writes: its first task becomes a root.
        for &k in kids {
            if below.contains_key(&Some(k)) {
                below.values_mut().for_each(|v| v.retain(|&c| c != k));
                walk(k, None, &mut below, &mut out);
            }
        }
        guides(&out, in_epic)
    }

    pub fn cur_task(&self) -> Option<usize> {
        match self.rows.get(self.sel)? {
            Row::Task(i) => Some(*i),
            Row::Epic(_) => None,
        }
    }

    pub fn cur_epic(&self) -> Option<&str> {
        match self.rows.get(self.sel)? {
            Row::Epic(e) => Some(e),
            Row::Task(_) => None,
        }
    }

    /// Every space-separated word of the filter appears in the task's id, title or epic, in any order.
    pub fn search_hit(&self, t: &Task) -> bool {
        !self.search.trim().is_empty()
            && has_words(&format!("{} {} {}", t.id, t.title, t.epic), &self.search)
    }

    /// Task rows the filter shows; the header counts them.
    pub fn shown_tasks(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| matches!(r, Row::Task(_)))
            .count()
    }

    pub fn kids(&self, epic: &str) -> usize {
        self.tasks.iter().filter(|t| t.epic == epic).count()
    }

    pub fn epic_deps(&self, epic: &str) -> &str {
        self.epics
            .iter()
            .find(|(e, _)| e == epic)
            .map_or("", |(_, d)| d.as_str())
    }

    /// The key `Extra` is fetched under for the selected row.
    pub fn extra_key(&self) -> String {
        if self.mode == Mode::Done {
            return self
                .done
                .get(self.done_sel)
                .map_or(String::new(), |d| format!("done:{}", d.id));
        }
        match self.rows.get(self.sel) {
            Some(Row::Task(i)) => self.tasks[*i].id.clone(),
            Some(Row::Epic(e)) => format!("epic:{e}"),
            None => String::new(),
        }
    }

    /// Next (dir 1) or previous (dir -1) task row matching the search, wrapping past epic headers.
    pub fn search_jump(&mut self, dir: isize) {
        let n = self.rows.len() as isize;
        if self.search.is_empty() || n == 0 {
            return;
        }
        for step in 1..=n {
            let i = (self.sel as isize + dir * step).rem_euclid(n) as usize;
            if let Row::Task(t) = self.rows[i] {
                if self.search_hit(&self.tasks[t]) {
                    self.sel = i;
                    return;
                }
            }
        }
    }

    pub fn toggle_collapse(&mut self) {
        let Some(e) = self.cur_epic().map(String::from) else {
            return;
        };
        match self.collapsed.iter().position(|c| *c == e) {
            Some(p) => {
                self.collapsed.remove(p);
            }
            None => self.collapsed.push(e),
        }
        self.build_rows();
    }

    pub fn task_path(&self, t: &Task) -> PathBuf {
        self.backlog_dir().join(&t.file)
    }

    pub fn clear_cache(&mut self) {
        self.cache = None;
    }

    /// A move resets the detail scroll from the render path, so no key handler has to.
    pub fn sync_det_scroll(&mut self) {
        let k = self.extra_key();
        if self.det_row.as_ref() != Some(&k) {
            self.det_row = Some(k);
            self.det_top = 0;
        }
    }

    /// The detail document for the selected row, built once per (row, view, width); `App::sync_extra` runs first.
    pub fn detail(&mut self, width: usize) -> &[DetLine] {
        let width = width.max(1);
        let key = self.extra_key();
        let fresh = self
            .cache
            .as_ref()
            .is_some_and(|c| c.key == key && c.view == self.det_view && c.width == width);
        if !fresh {
            self.det_builds += 1;
            self.cache = Some(DetCache {
                key,
                view: self.det_view,
                width,
                lines: detail::build(self, width),
            });
        }
        &self.cache.as_ref().unwrap().lines
    }

    /// The selected row's identity (task id, or epic name), which survives a reload.
    pub fn ident(&self) -> Option<Result<String, String>> {
        Some(match self.rows.get(self.sel)? {
            Row::Task(i) => Ok(self.tasks[*i].id.clone()),
            Row::Epic(e) => Err(e.clone()),
        })
    }

    pub fn reselect(&mut self, id: Option<Result<String, String>>) {
        let found = self.rows.iter().position(|r| match (&id, r) {
            (Some(Ok(id)), Row::Task(i)) => self.tasks[*i].id == *id,
            (Some(Err(e)), Row::Epic(n)) => e == n,
            _ => false,
        });
        if let Some(i) = found {
            self.sel = i;
        }
    }
}

/// Every space-separated word of `query` appears in `hay`, in any order and any case.
fn has_words(hay: &str, query: &str) -> bool {
    let hay = hay.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|w| hay.contains(w))
}

/// Indexes of the picker rows the filter keeps.
pub fn pick_hits(items: &[(String, String)], query: &str) -> Vec<usize> {
    (0..items.len())
        .filter(|&i| has_words(&items[i].1, query))
        .collect()
}

fn walk(
    node: usize,
    up: Option<usize>,
    below: &mut HashMap<Option<usize>, Vec<usize>>,
    out: &mut Vec<(usize, Option<usize>)>,
) {
    out.push((node, up));
    for c in below.remove(&Some(node)).unwrap_or_default() {
        walk(c, Some(node), below, out);
    }
}

/// Adds the tree guide of each row. An only dependant keeps the column of the row above and gets `\u{2193}`, so the indent counts branches, not depth. Siblings get `\u{251c}\u{2500} ` or `\u{2514}\u{2500} `. Loose roots have no guide.
fn guides(rows: &[(usize, Option<usize>)], in_epic: bool) -> Vec<(usize, String, Option<usize>)> {
    let mut left: HashMap<Option<usize>, usize> = HashMap::new();
    for (_, up) in rows {
        *left.entry(*up).or_default() += 1;
    }
    let total = left.clone();
    let mut of: HashMap<usize, String> = HashMap::new();
    rows.iter()
        .map(|&(i, up)| {
            let n = left.entry(up).or_default();
            *n -= 1;
            let own = if *n == 0 {
                "\u{2514}\u{2500} "
            } else {
                "\u{251c}\u{2500} "
            };
            // The columns of the row above, with only the lines that run on below it.
            let mut g = up
                .map_or("", |p| of[&p].as_str())
                .replace("\u{251c}\u{2500}", "\u{2502} ")
                .replace(['\u{2514}', '\u{2500}', '\u{2193}'], " ");
            if up.is_some() && total[&up] == 1 {
                g.truncate(g.len().saturating_sub(2));
                if g.is_empty() {
                    g.push(' ');
                }
                g.push_str("\u{2193} ");
            } else if up.is_some() || in_epic {
                g.push_str(own);
            }
            of.insert(i, g.clone());
            (i, g, up)
        })
        .collect()
}
