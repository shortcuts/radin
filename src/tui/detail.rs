use super::model::{DetView, Mode, Model};
use super::palette::Palette;
use super::text::{age_cell, clean, dwidth, fit, md_lead, md_line, wrap_at, MdStyle};
use crate::Out;
use std::fs;

const MAX_LINES: usize = 1024;
const LABEL: usize = 10;
/// Prose past this many columns reads badly, so a wide pane keeps its text in a column.
const MEASURE: usize = 92;

/// A colour role a detail span asks for; the view maps it onto the palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Dim,
    Key,
    Ok,
    Warn,
    Bad,
    Cat(usize),
    Prio(usize),
}

/// Status glyph, its word and its tone: running, failed or blocked, planned and ready, else waiting.
pub fn status_of(m: &Model, t: &super::task::Task) -> (char, &'static str, Tone) {
    match m.steps.get(&t.id).map(|s| s.status.as_str()) {
        Some("in_progress") => ('\u{25cf}', "running", Tone::Ok),
        Some("failed") => ('\u{2715}', "failed", Tone::Bad),
        Some("blocked") => ('\u{2715}', "blocked", Tone::Bad),
        _ if t.planned => ('\u{25d0}', "planned", Tone::Warn),
        _ => ('\u{25cb}', "backlog", Tone::Dim),
    }
}

/// Only a run state earns a glyph in a list; planning and priority stay in the pane.
pub fn run_glyph(m: &Model, t: &super::task::Task) -> (char, Tone) {
    match m.steps.get(&t.id).map(|s| s.status.as_str()) {
        Some("in_progress") => ('\u{25cf}', Tone::Ok),
        Some("failed" | "blocked") => ('\u{2715}', Tone::Bad),
        _ => (' ', Tone::Dim),
    }
}

/// Grey while fresh, yellow past a month, red past a quarter.
pub fn age_tone(created: &str, now: i64) -> Tone {
    match super::text::age_days(created, now) {
        Some(d) if d >= 90 => Tone::Bad,
        Some(d) if d >= 30 => Tone::Warn,
        _ => Tone::Dim,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DetLine {
    pub text: String,
    pub rule: bool,
    pub style: MdStyle,
    /// Leading columns painted dim: a field line's label.
    pub label: usize,
    /// Column of the active name in the `body  plan` marker line.
    pub mark: Option<usize>,
    /// `(column, width, tone)` runs painted over the line.
    pub spans: Vec<(usize, usize, Tone)>,
}

struct Doc {
    width: usize,
    lines: Vec<DetLine>,
}

impl Doc {
    fn full(&self) -> bool {
        self.lines.len() >= MAX_LINES
    }

    fn rule(&mut self) {
        if !self.full() {
            self.lines.push(DetLine {
                text: String::new(),
                rule: true,
                style: MdStyle::Plain,
                label: 0,
                mark: None,
                spans: Vec::new(),
            });
        }
    }

    /// One source line, wrapped at the pane width; each continuation indents to the content column. An `indent_override` marks a field, whose value is not markdown.
    fn line(&mut self, src: &str, indent_override: Option<usize>) {
        let src = clean(src);
        let ((text, style, indent), lead) = match indent_override {
            Some(indent) => ((src, MdStyle::Plain, indent), 0),
            None => (md_line(&src), md_lead(&src)),
        };
        let avail = self.width.saturating_sub(indent).max(8);
        let mut t = text.as_str();
        let mut first = true;
        while !self.full() {
            let mut cut = wrap_at(t, if first { self.width } else { avail });
            // A field's first break must fall after its label, or a long unbroken value leaves the label alone.
            if first && indent_override.is_some_and(|i| i > 0) && cut <= indent {
                cut = fit(t, self.width).len().max(1);
            }
            let pad = if first {
                String::new()
            } else {
                " ".repeat(indent)
            };
            self.lines.push(DetLine {
                text: format!("{pad}{}", &t[..cut]),
                rule: false,
                style,
                label: 0,
                mark: None,
                spans: if first && lead > 0 {
                    vec![(0, lead.min(cut), Tone::Key)]
                } else {
                    Vec::new()
                },
            });
            first = false;
            t = t[cut..].trim_start_matches(' ');
            if t.is_empty() {
                return;
            }
        }
    }

    /// The name at the top of the pane, wrapped whole.
    fn title(&mut self, text: &str) {
        let text = clean(text);
        let mut rest = text.as_str();
        while !rest.is_empty() && !self.full() {
            let cut = wrap_at(rest, self.width);
            self.lines.push(DetLine {
                text: rest[..cut].to_string(),
                rule: false,
                style: MdStyle::Title,
                label: 0,
                mark: None,
                spans: Vec::new(),
            });
            rest = rest[cut..].trim_start_matches(' ');
        }
    }

    /// Coloured facts: status, priority, category, planning need and age. A narrow pane wraps them between two facts.
    fn chips(&mut self, m: &Model, t: &super::task::Task, needs_plan: bool) {
        let (glyph, word, tone) = status_of(m, t);
        let mut items = Vec::new();
        if let Some(n) = m.order.get(&t.id) {
            items.push((format!("run #{n}"), Tone::Key));
        }
        items.push((format!("{glyph} {word}"), tone));
        if !t.prio.is_empty() {
            let band = Palette::prio_band(&t.prio).map_or(Tone::Dim, Tone::Prio);
            items.push((format!("P{}", t.prio), band));
        }
        let cat = super::model::CATEGORIES.iter().position(|c| *c == t.cat);
        items.push((t.cat.clone(), Tone::Cat(cat.unwrap_or(4))));
        if needs_plan && !t.planned {
            items.push(("needs plan".to_string(), Tone::Warn));
        }
        let age = age_cell(&t.created, m.now);
        if !age.is_empty() {
            items.push((format!("{age} old"), age_tone(&t.created, m.now)));
        }
        let row = |text, spans| DetLine {
            text,
            rule: false,
            style: MdStyle::Plain,
            label: 0,
            mark: None,
            spans,
        };
        let (mut text, mut spans) = (String::new(), Vec::new());
        for (s, tone) in items {
            if !text.is_empty() && dwidth(&text) + 5 + dwidth(&s) > self.width {
                self.lines
                    .push(row(std::mem::take(&mut text), std::mem::take(&mut spans)));
            }
            if !text.is_empty() {
                spans.push((dwidth(&text) + 2, 1, Tone::Dim));
                text.push_str("  \u{b7}  ");
            }
            spans.push((dwidth(&text), dwidth(&s), tone));
            text.push_str(&s);
        }
        self.lines.push(row(text, spans));
    }

    fn field(&mut self, label: &str, val: &str) {
        let first = self.lines.len();
        self.line(&format!("{label:<LABEL$} {val}"), Some(LABEL + 1));
        if let Some(l) = self.lines.get_mut(first) {
            l.label = LABEL;
        }
    }

    fn file(&mut self, path: &std::path::Path) -> bool {
        match fs::read_to_string(path) {
            Ok(t) => {
                for l in t.lines() {
                    self.line(l, None);
                }
                true
            }
            Err(_) => false,
        }
    }
}

/// A `meta` plan path is absolute or relative to the namespace dir, so the pane and the composed document open the same file.
fn plan_abs(m: &Model, p: &str) -> std::path::PathBuf {
    if p.starts_with('/') {
        p.into()
    } else {
        m.ns.join(p)
    }
}

fn plans(meta: &[String]) -> impl Iterator<Item = &str> {
    meta.iter().filter_map(|l| l.strip_prefix("plan\t"))
}

/// The label a `backlog meta` key reads as in the pane.
fn meta_label(k: &str) -> &str {
    match k {
        "skill" | "skills" => "skill",
        "location" => "location",
        "complexity" => "complexity",
        "exclusive" => "exclusive",
        "origin" => "origin",
        "facts" => "facts",
        "acceptance" => "accept",
        other => other,
    }
}

/// `id -- title` for a task id, or the id alone when it left the backlog.
fn titled(m: &Model, id: &str) -> String {
    match m.tasks.iter().find(|t| t.id == id) {
        Some(t) => format!("{id} -- {}", t.title),
        None => format!("{id} (not in the backlog)"),
    }
}

impl Doc {
    /// One field per value: the label on the first line only.
    fn fields(&mut self, label: &str, vals: impl IntoIterator<Item = String>) {
        for (i, v) in vals.into_iter().enumerate() {
            self.field(if i == 0 { label } else { "" }, &v);
        }
    }
}

fn task_doc(d: &mut Doc, m: &Model, ti: usize) {
    let t = &m.tasks[ti];
    let meta = |k: &str| -> Vec<String> {
        t.meta
            .iter()
            .filter_map(|l| l.split_once('\t').filter(|(mk, _)| *mk == k))
            .map(|(_, v)| v.to_string())
            .collect()
    };
    d.title(&t.title);
    d.chips(m, t, meta("planning").iter().any(|v| v == "needed"));
    d.rule();
    d.field("id", &t.id);
    if let Some(s) = m.steps.get(&t.id) {
        d.field(
            "run",
            &format!("{}  order {}  attempts {}", s.status, s.order, s.attempts),
        );
        if !s.note.is_empty() {
            d.field("note", &s.note);
        }
    }
    if !t.created.is_empty() {
        d.field("created", &t.created);
    }
    if !t.epic.is_empty() {
        d.field("epic", &t.epic);
    }
    let deps: Vec<String> = t
        .deps
        .split([',', ' '])
        .filter(|s| !s.is_empty())
        .map(|id| titled(m, id))
        .collect();
    d.fields("depends", deps);
    let blocks: Vec<String> = m
        .tasks
        .iter()
        .filter(|o| o.deps.split([',', ' ']).any(|x| x == t.id))
        .map(|o| titled(m, &o.id))
        .collect();
    d.fields("blocks", blocks);
    for k in [
        "complexity",
        "location",
        "skill",
        "origin",
        "exclusive",
        "facts",
        "acceptance",
    ] {
        d.fields(meta_label(k), meta(k));
    }
    let shown = [
        "plan",
        "planning",
        "complexity",
        "location",
        "skill",
        "origin",
        "exclusive",
        "facts",
        "acceptance",
    ];
    for l in &t.meta {
        let (k, v) = l.split_once('\t').unwrap_or((l, ""));
        if !shown.contains(&k) {
            d.field(k, v);
        }
    }
    if m.extra.key == t.id {
        d.fields("decide", m.extra.lines.iter().map(|q| format!("? {q}")));
    }
    let plan = m.det_view == DetView::Plan;
    let at = d.lines.len();
    d.line("body  plan", Some(0));
    if let Some(l) = d.lines.get_mut(at) {
        l.mark = Some(if plan { 6 } else { 0 });
    }
    d.rule();
    d.line("", None);
    if !plan {
        d.file(&m.task_path(t));
        return;
    }
    let mut any = false;
    for rel in plans(&t.meta) {
        d.line(&format!("### {rel}"), None);
        d.line("", None);
        if !d.file(&plan_abs(m, rel)) {
            d.line("(plan file missing)", None);
        }
        d.line("", None);
        any = true;
    }
    if !any {
        d.line("(no plan yet -- run /radin-plan)", None);
    }
}

fn epic_doc(d: &mut Doc, m: &Model, e: &str) {
    let kids: Vec<&super::task::Task> = m.tasks.iter().filter(|t| t.epic == e).collect();
    d.title(&format!("epic: {e}"));
    d.rule();
    let planned = kids.iter().filter(|t| t.planned).count();
    d.field("tasks", &format!("{} ({planned} planned)", kids.len()));
    let deps = m.epic_deps(e);
    if !deps.is_empty() {
        d.field("depends", &deps.replace(',', ", "));
    }
    let by: Vec<&str> = m
        .epics
        .iter()
        .filter(|(_, d)| d.split(',').any(|x| x == e))
        .map(|(n, _)| n.as_str())
        .collect();
    if !by.is_empty() {
        d.field("needed by", &by.join(", "));
    }
    d.rule();
    d.line("", None);
    if m.extra.key == format!("epic:{e}") && !m.extra.lines.is_empty() {
        for l in &m.extra.lines {
            d.line(l, None);
        }
        d.line("", None);
    }
    d.line("## tasks", None);
    d.line("", None);
    if kids.is_empty() {
        d.line("(no task yet -- press m on a task to move it here)", None);
    }
    for t in kids {
        let (glyph, tone) = run_glyph(m, t);
        let num = m
            .order
            .get(&t.id)
            .map_or("\u{b7}".to_string(), |o| o.to_string());
        let at = d.lines.len();
        d.line(&format!("{glyph} {num:>3}  {}", t.title), Some(7));
        if let Some(l) = d.lines.get_mut(at) {
            l.spans = vec![(0, 1, tone), (2, 3, Tone::Dim)];
        }
    }
}

fn done_doc(d: &mut Doc, m: &Model) {
    let Some(r) = m.done.get(m.done_sel) else {
        return;
    };
    d.title(if r.title.is_empty() { &r.id } else { &r.title });
    d.rule();
    if m.extra.key != format!("done:{}", r.id) {
        return;
    }
    for l in &m.extra.lines {
        let (k, v) = l.split_once('\t').unwrap_or((l, ""));
        if !v.is_empty() {
            d.field(k, v);
        }
    }
}

pub fn build(m: &Model, width: usize) -> Vec<DetLine> {
    let mut d = Doc {
        width: width.min(MEASURE),
        lines: Vec::new(),
    };
    if m.mode == Mode::Done {
        done_doc(&mut d, m);
    } else if let Some(ti) = m.cur_task() {
        task_doc(&mut d, m, ti);
    } else if let Some(e) = m.cur_epic() {
        epic_doc(&mut d, m, e);
    }
    d.lines
}

/// The whole human-side composition `v` pages: everything the agent-facing stack keeps behind pointers.
pub fn compose(m: &Model, bl: &dyn Fn(&[&str]) -> Out) -> String {
    let desc = |epic: &str| {
        let (code, out, _) = bl(&["epic-show", epic]);
        if code == 0 && !out.is_empty() {
            out
        } else {
            "(no description)\n".to_string()
        }
    };
    let mut f = String::new();
    let Some(ti) = m.cur_task() else {
        let e = m.cur_epic().unwrap_or("");
        f += &format!("# epic: {e}\n\n{}\n## Tasks\n\n", desc(e));
        for t in m.tasks.iter().filter(|t| t.epic == e) {
            f += &format!("- {}\n", t.title);
        }
        return f;
    };
    let t = &m.tasks[ti];
    let prio = if t.prio.is_empty() {
        "(unset)"
    } else {
        &t.prio
    };
    f += &format!(
        "# {}\n\nid: {}\ncategory: {}\npriority: {prio}\n\n## Task\n\n",
        t.title, t.id, t.cat
    );
    f += &fs::read_to_string(m.task_path(t)).unwrap_or_default();
    f += "\n## Epic\n\n";
    if t.epic.is_empty() {
        f += "(ungrouped)\n";
    } else {
        f += &format!("{}\n\n{}", t.epic, desc(&t.epic));
    }
    f += "\n## Plans\n\n";
    let mut any = false;
    for p in plans(&t.meta) {
        f += &format!("### {p}\n\n");
        f += &fs::read_to_string(plan_abs(m, p)).unwrap_or_else(|_| "(plan file missing)\n".into());
        f += "\n";
        any = true;
    }
    if !any {
        f += "(no plan)\n";
    }
    f += "\n## Depends on\n\n";
    if t.deps.is_empty() {
        return f + "(none)\n";
    }
    for tok in t.deps.split([',', ' ']).filter(|s| !s.is_empty()) {
        let title = m
            .tasks
            .iter()
            .find(|x| x.id == tok)
            .map(|x| x.title.clone())
            .or_else(|| {
                let (_, out, _) = bl(&["find", tok]);
                out.lines()
                    .next()
                    .and_then(|l| l.split('\t').nth(2))
                    .map(String::from)
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "(unknown id)".into());
        f += &format!("- {tok} -- {title}\n");
    }
    f
}
