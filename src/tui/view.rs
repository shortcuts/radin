use super::actions::{self, Scope};
use super::app::App;
use super::detail::{run_glyph, Tone};
use super::model::{DoneRow, Mode, Overlay, Row};
use super::text::{clean, dwidth, fit, wrap_at, MdStyle};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::Frame;

const ROW_MAX_LINES: usize = 3;

type Span = (usize, usize, Style);

enum Bar {
    Plain,
    Head,
    Keys,
}

fn clip(buf: &Buffer, r: Rect) -> Rect {
    r.intersection(buf.area)
}

/// One row padded to `w` columns in `base`, with column spans restyled on top.
fn line(buf: &mut Buffer, x: usize, y: usize, w: usize, text: &str, base: Style, spans: &[Span]) {
    let area = buf.area;
    if y >= area.height as usize || x >= area.width as usize || w == 0 {
        return;
    }
    let w = w.min(area.width as usize - x);
    buf.set_style(clip(buf, Rect::new(x as u16, y as u16, w as u16, 1)), base);
    buf.set_stringn(x as u16, y as u16, text, w, base);
    for &(at, len, st) in spans {
        if at < w && len > 0 {
            buf.set_style(
                clip(
                    buf,
                    Rect::new((x + at) as u16, y as u16, len.min(w - at) as u16, 1),
                ),
                st,
            );
        }
    }
}

fn bar(buf: &mut Buffer, app: &App, y: usize, text: &str, mode: Bar) {
    let mut spans: Vec<Span> = Vec::new();
    let col = |byte: usize| dwidth(&text[..byte]);
    match mode {
        Bar::Plain => {}
        Bar::Head => {
            let end = text.find("  ").unwrap_or(text.len());
            spans.push((0, dwidth(&text[..end]), app.pal.title));
        }
        Bar::Keys => {
            let mut p = 0;
            while p < text.len() {
                let word = text[p..].find(' ').unwrap_or(text.len() - p);
                spans.push((col(p), dwidth(&text[p..p + word]), app.pal.key));
                let Some(e) = text[p..].find("  ") else { break };
                p += e + text[p + e..].len() - text[p + e..].trim_start_matches(' ').len();
            }
        }
    }
    line(
        buf,
        0,
        y,
        app.size.0 as usize,
        &clean(text),
        app.pal.bar,
        &spans,
    );
}

fn put(buf: &mut Buffer, x: usize, y: usize, text: &str, style: Style) {
    let area = buf.area;
    if y < area.height as usize && x < area.width as usize {
        buf.set_stringn(x as u16, y as u16, text, area.width as usize - x, style);
    }
}

/// A rounded border around the `h` content rows below `top`, `w` columns wide from `x`, its title set into the top edge.
fn boxed(buf: &mut Buffer, app: &App, top: usize, x: usize, h: usize, w: usize, title: &str) {
    if w < 2 {
        return;
    }
    let b = app.pal.border;
    let rule = |n: usize| "\u{2500}".repeat(n);
    put(buf, x, top, &format!("\u{256d}{}\u{256e}", rule(w - 2)), b);
    let tw = dwidth(title) + 2;
    if !title.is_empty() && tw + 3 <= w {
        put(buf, x + 2, top, &format!(" {title} "), app.pal.title);
    }
    for i in 1..=h {
        put(buf, x, top + i, "\u{2502}", b);
        put(buf, x + w - 1, top + i, "\u{2502}", b);
    }
    put(
        buf,
        x,
        top + h + 1,
        &format!("\u{2570}{}\u{256f}", rule(w - 2)),
        b,
    );
}

fn header(app: &App) -> String {
    let m = &app.m;
    let yn = |v: Option<bool>| match v {
        None => "?",
        Some(true) => "yes",
        Some(false) => "no",
    };
    let mut h = format!("radin backlog  {} task(s)", m.tasks.len());
    if !m.rows.is_empty() {
        h += &format!("  [{}/{}]", m.sel + 1, m.rows.len());
    }
    h += &format!("  par:{}  sort:{}", yn(m.session), m.sort.name());
    if !m.search.trim().is_empty() {
        h += &format!("  filter:/{} {} shown", m.search.trim(), m.shown_tasks());
    }
    let mut run: Vec<(&str, usize)> = Vec::new();
    for t in &m.tasks {
        if let Some(st) = m.steps.get(&t.id).map(|s| s.status.as_str()) {
            match run.iter_mut().find(|(k, _)| *k == st) {
                Some((_, n)) => *n += 1,
                None => run.push((st, 1)),
            }
        }
    }
    for (k, n) in run.iter().filter(|(k, _)| *k != "pending") {
        h += &format!("  {k}:{n}");
    }
    let planned = m.tasks.iter().filter(|t| t.planned).count();
    if planned > 0 {
        h += &format!("  planned:{planned}");
    }
    if !m.epics.is_empty() {
        h += &format!("  epics:{}", m.epics.len());
    }
    h
}

const DEP_W: usize = 11;
/// Below this inner width the dependency column goes too.
const DEP_MIN_IW: usize = 40;

/// Where each column starts and how wide the title between them is.
struct Cols {
    /// Cursor bar, glyph and the execution number with its gap.
    pre: usize,
    order_w: usize,
    deps: bool,
}

impl Cols {
    fn new(app: &App, iw: usize) -> Cols {
        let order_w = app.m.order.len().to_string().len().max(2);
        Cols {
            pre: 3 + order_w + 2,
            order_w,
            deps: iw >= DEP_MIN_IW,
        }
    }

    fn suffix(&self) -> usize {
        usize::from(self.deps) * (1 + DEP_W)
    }

    /// Room for a title after the tree guide of `guide` columns.
    fn title_w(&self, iw: usize, guide: usize) -> usize {
        iw.saturating_sub(self.pre + guide + self.suffix()).max(8)
    }
}

/// `\u{2190} 3 7 +2`: the execution numbers of the first two tasks this one waits on besides the one it hangs under, then how many more.
fn deps_cell(app: &App, t: &super::task::Task, parent: Option<usize>) -> String {
    let up = parent.map(|p| app.m.tasks[p].id.as_str());
    let mut nums: Vec<usize> = t
        .deps
        .split([',', ' '])
        .filter(|id| Some(*id) != up)
        .filter_map(|id| app.m.order.get(id).copied())
        .collect();
    nums.sort_unstable();
    if nums.is_empty() {
        return String::new();
    }
    let mut out = String::from("\u{2190}");
    for n in nums.iter().take(2) {
        out += &format!(" {n}");
    }
    if nums.len() > 2 {
        out += &format!(" +{}", nums.len() - 2);
    }
    out
}

fn tone(pal: &super::palette::Palette, t: Tone) -> Style {
    match t {
        Tone::Dim => pal.dim,
        Tone::Key => pal.key,
        Tone::Ok => pal.ok,
        Tone::Warn => pal.warn,
        Tone::Bad => pal.bad,
        Tone::Cat(i) => pal.cat[i.min(4)],
        Tone::Prio(i) => pal.prio[i.min(2)],
    }
}

fn status_glyph(app: &App, t: &super::task::Task) -> (char, Style) {
    let (g, t) = run_glyph(&app.m, t);
    (g, tone(&app.pal, t))
}

fn row_lines(app: &App, i: usize, iw: usize) -> usize {
    let Row::Task(ti) = app.m.rows[i] else {
        return 1;
    };
    let avail = Cols::new(app, iw).title_w(iw, dwidth(&app.m.tree[i].0));
    let title = clean(&app.m.tasks[ti].title);
    let mut t = title.as_str();
    let mut n = 0;
    while !t.is_empty() && n < ROW_MAX_LINES {
        t = t[wrap_at(t, avail)..].trim_start_matches(' ');
        n += 1;
    }
    n.max(1)
}

/// Scrolls so every wrapped line of the selected row is on screen.
fn clamp_top(app: &App, h: usize, iw: usize) -> usize {
    let sel = app.m.sel;
    if app.m.rows.is_empty() {
        return 0;
    }
    let top = app.m.top.min(sel);
    // Walk up from the selection so a jump costs one screen of rows, not the whole gap.
    let mut first = sel;
    let mut used = row_lines(app, sel, iw);
    while first > top {
        let n = row_lines(app, first - 1, iw);
        if used + n > h {
            break;
        }
        used += n;
        first -= 1;
    }
    first
}

fn draw_list(buf: &mut Buffer, app: &mut App, lw: usize, list_h: usize) {
    let iw = lw.saturating_sub(2);
    app.m.top = clamp_top(app, list_h, iw);
    let pal = app.pal.clone();
    let mut used = 0;
    if app.m.rows.is_empty() {
        let empty = if app.m.search.trim().is_empty() {
            "  (no tasks) press a to create one".to_string()
        } else {
            clean(&format!(
                "  no task matches /{}  (esc clears)",
                app.m.search.trim()
            ))
        };
        line(buf, 1, 2, iw, &empty, pal.dim, &[]);
        return;
    }
    let cols = Cols::new(app, iw);
    for i in app.m.top..app.m.rows.len() {
        if used >= list_h {
            break;
        }
        let on = i == app.m.sel;
        let base = if on { pal.sel } else { Style::new() };
        let cursor = if on { "\u{258c}" } else { " " };
        let ti = match &app.m.rows[i] {
            Row::Epic(e) => {
                let mark = if app.m.collapsed.contains(e) {
                    "\u{25b8}"
                } else {
                    "\u{25be}"
                };
                let total = app.m.kids(e);
                let count = if total == 0 {
                    "empty".to_string()
                } else if app.m.search.trim().is_empty() {
                    total.to_string()
                } else {
                    let m = &app.m;
                    let shown = m
                        .rows
                        .iter()
                        .filter(|r| matches!(r, Row::Task(t) if m.tasks[*t].epic == *e))
                        .count();
                    format!("{shown}/{total}")
                };
                let name = clean(e);
                let after = app.m.epic_deps(e);
                let after = if after.is_empty() {
                    String::new()
                } else {
                    format!("  after {}", after.replace(',', ", "))
                };
                let text = format!("{cursor}{mark} {name}  {count}{after}");
                let name_end = dwidth(&format!("{cursor}{mark} {name}"));
                let head = if total == 0 { pal.dim } else { pal.epic };
                line(
                    buf,
                    1,
                    2 + used,
                    iw,
                    &text,
                    base,
                    &[
                        (0, 1, pal.key),
                        (1, name_end - 1, head),
                        (name_end, dwidth(&text) - name_end, pal.dim),
                    ],
                );
                used += 1;
                continue;
            }
            Row::Task(ti) => *ti,
        };
        let t = &app.m.tasks[ti];
        let (glyph, gstyle) = status_glyph(app, t);
        let guide = app.m.tree[i].0.clone();
        let gw = dwidth(&guide);
        let avail = cols.title_w(iw, gw);
        let title = clean(&t.title);
        let mut rest = title.as_str();
        let n = row_lines(app, i, iw);
        let num = app
            .m
            .order
            .get(&t.id)
            .map_or("\u{b7}".to_string(), |o| o.to_string());
        for ln in 0..n {
            if used >= list_h {
                break;
            }
            let cut = wrap_at(rest, avail);
            let chunk = &rest[..cut];
            let pad = " ".repeat(avail.saturating_sub(dwidth(chunk)));
            let y = 2 + used;
            if ln == 0 {
                let dep = if cols.deps {
                    let cell = deps_cell(app, t, app.m.tree[i].1);
                    format!(" {:<DEP_W$}", fit(&cell, DEP_W))
                } else {
                    String::new()
                };
                let text = format!(
                    "{cursor}{glyph} {num:>ow$}  {guide}{chunk}{pad}{dep}",
                    ow = cols.order_w
                );
                let mut spans = vec![
                    (0, 1, pal.key),
                    (1, 1, gstyle),
                    (3, cols.order_w, pal.dim),
                    (cols.pre, gw, pal.dim),
                ];
                if cols.deps {
                    spans.push((cols.pre + gw + avail + 1, DEP_W, pal.dim));
                }
                line(buf, 1, y, iw, &text, base, &spans);
            } else {
                let cont = guide
                    .replace('\u{251c}', "\u{2502}")
                    .replace(['\u{2514}', '\u{2500}'], " ");
                let text = format!("{}{cont}{chunk}", " ".repeat(cols.pre));
                line(buf, 1, y, iw, &text, base, &[(cols.pre, gw, pal.dim)]);
            }
            rest = rest[cut..].trim_start_matches(' ');
            used += 1;
        }
    }
}

fn detail_pane(buf: &mut Buffer, app: &mut App, x: usize, width: usize, h: usize) {
    // One blank column each side keeps the text off the border.
    let (x, width) = (x + 1, width.saturating_sub(2));
    app.m.sync_det_scroll();
    let pal = app.pal.clone();
    let color = pal.color;
    let top = {
        let n = app.m.detail(width).len();
        app.m.det_top = app.m.det_top.min(n.saturating_sub(h));
        app.m.det_top
    };
    let doc = app.m.detail(width).to_vec();
    for i in 0..h {
        let y = 2 + i;
        let Some(l) = doc.get(top + i) else { continue };
        if l.rule {
            put(buf, x, y, &"\u{2500}".repeat(width), pal.border);
            continue;
        }
        let md = match l.style {
            MdStyle::Plain => Style::new(),
            MdStyle::Title if !color => Style::new().add_modifier(Modifier::BOLD),
            MdStyle::Title => pal.strong,
            MdStyle::Bold if color => pal.title,
            MdStyle::Bold => Style::new().add_modifier(Modifier::BOLD),
            _ if !color => Style::new(),
            MdStyle::Dim => Style::new().add_modifier(Modifier::DIM),
        };
        let mut spans: Vec<Span> = vec![match (l.mark, l.label) {
            (Some(at), _) => (at, 4, pal.title),
            (None, n) if n > 0 => (0, n, pal.dim),
            _ => (0, dwidth(&l.text), md),
        }];
        spans.extend(l.spans.iter().map(|&(at, n, t)| (at, n, tone(&pal, t))));
        line(buf, x, y, width, &l.text, Style::new(), &spans);
    }
}

fn done_row(r: &DoneRow) -> String {
    let short: String = r.commit.chars().take(12).collect();
    let day: String = r.ts.chars().take(10).collect();
    let name = if r.title.is_empty() { &r.id } else { &r.title };
    format!(" {short:<12} {day:<10} {name}")
}

fn draw_done(buf: &mut Buffer, app: &mut App, lw: usize, list_h: usize) {
    let m = &mut app.m;
    if m.done_sel < m.done_top {
        m.done_top = m.done_sel;
    }
    if m.done_sel >= m.done_top + list_h {
        m.done_top = m.done_sel + 1 - list_h;
    }
    let (top, sel) = (m.done_top, m.done_sel);
    let rows: Vec<String> = m.done.iter().skip(top).take(list_h).map(done_row).collect();
    let n = m.done.len();
    let pal = app.pal.clone();
    bar(
        buf,
        app,
        0,
        &format!("radin done  {n} completed  (read-only)"),
        Bar::Head,
    );
    if n == 0 {
        line(
            buf,
            1,
            2,
            lw.saturating_sub(2),
            "  (nothing completed yet)",
            Style::new(),
            &[],
        );
    }
    for (i, r) in rows.iter().enumerate() {
        let selected = top + i == sel;
        let span = (1, 23, if selected { Style::new() } else { pal.dim });
        let base = if selected { pal.sel } else { Style::new() };
        line(
            buf,
            1,
            2 + i,
            lw.saturating_sub(2),
            &clean(r),
            base,
            &[span],
        );
    }
    boxed(buf, app, 1, 0, list_h, lw, "done");
}

/// A picker as a box over the frame, sized to its rows, with the selected row marked and the scroll position in the bottom edge.
fn draw_pick(buf: &mut Buffer, app: &mut App) {
    let (sw, sh) = (app.size.0 as usize, app.size.1 as usize);
    let pal = app.pal.clone();
    let Overlay::Pick {
        title,
        multi,
        items,
        marked,
        sel,
        top,
        ..
    } = &mut app.m.overlay
    else {
        return;
    };
    let rows = items.len().max(1).min(sh.saturating_sub(5));
    if rows == 0 || sw < 12 {
        return;
    }
    if *sel < *top {
        *top = *sel;
    }
    if *sel >= *top + rows {
        *top = *sel + 1 - rows;
    }
    let (title, multi, sel, top, n) = (clean(title), *multi, *sel, *top, items.len());
    let mark_w = if multi { 4 } else { 0 };
    let widest = items.iter().map(|(_, l)| dwidth(l)).max().unwrap_or(0);
    let w = (widest + mark_w + 6)
        .max(dwidth(&title) + 6)
        .max(30)
        .min(sw.saturating_sub(4).max(12));
    let iw = w - 2;
    let x = (sw - w) / 2;
    let lines: Vec<(String, bool)> = items
        .iter()
        .skip(top)
        .take(rows)
        .map(|(v, l)| {
            let tick = match (multi, marked.contains(v)) {
                (false, _) => "",
                (true, true) => "[x] ",
                (true, false) => "[ ] ",
            };
            (clean(&format!("{tick}{l}")), marked.contains(v))
        })
        .collect();
    boxed(buf, app, 1, x, rows, w, &title);
    for (i, (l, on_mark)) in lines.iter().enumerate() {
        let on = top + i == sel;
        let body = fit(l, iw.saturating_sub(3));
        let text = format!(
            " {} {body}{}",
            if on { "\u{258c}" } else { " " },
            " ".repeat(iw.saturating_sub(3 + dwidth(body)))
        );
        let mut spans: Vec<Span> = vec![(1, 1, pal.key)];
        if *on_mark {
            spans.push((3, 3, pal.key));
        }
        let base = if on { pal.sel } else { Style::new() };
        line(buf, x + 1, 2 + i, iw, &text, base, &spans);
    }
    if n > rows {
        let pos = format!(" {}/{n} ", sel + 1);
        put(buf, x + w - 2 - dwidth(&pos), 2 + rows, &pos, pal.dim);
    }
}

/// Char indices of `label` to highlight for `query`: a substring hit, else an in-order subsequence, else none (the hit was on the id).
fn hit_chars(label: &str, query: &str) -> Vec<usize> {
    let (l, q) = (label.to_ascii_lowercase(), query.to_ascii_lowercase());
    if q.is_empty() {
        return Vec::new();
    }
    if let Some(at) = l.find(&q) {
        let start = l[..at].chars().count();
        return (start..start + q.chars().count()).collect();
    }
    let mut want = q.chars().peekable();
    let mut out = Vec::new();
    for (i, c) in l.chars().enumerate() {
        if want.peek() == Some(&c) {
            out.push(i);
            want.next();
        }
    }
    if want.peek().is_some() {
        out.clear();
    }
    out
}

/// The `^p` palette, near the top like an editor's: the filter row, a rule, a fixed-height result list with key and group, and the match count in the bottom edge.
fn draw_palette(buf: &mut Buffer, app: &mut App) -> Option<(u16, u16)> {
    let (sw, sh) = (app.size.0 as usize, app.size.1 as usize);
    let Overlay::Palette { query, sel } = &app.m.overlay else {
        return None;
    };
    let (query, sel) = (query.clone(), *sel);
    let items = app.palette_items();
    let total = actions::matches("", app_scope(app)).len();
    let w = sw.saturating_sub(4).min(72);
    if w < 24 || sh < 7 {
        return None;
    }
    let pal = app.pal.clone();
    let x = (sw - w) / 2;
    let iw = w - 2;
    let rows = sh.saturating_sub(6).min(12);
    let top = sel.saturating_sub(rows - 1);
    for y in 1..rows + 5 {
        line(buf, x, y, w, "", pal.pop, &[]);
    }
    boxed(buf, app, 1, x, rows + 2, w, "commands");
    put(
        buf,
        x,
        3,
        &format!("\u{251c}{}\u{2524}", "\u{2500}".repeat(iw)),
        pal.border.patch(pal.pop),
    );
    let input = clean(&query);
    let prompt = format!("  \u{203a} {input}");
    let cur = dwidth(&prompt);
    let text = if input.is_empty() {
        format!("{prompt}Search commands")
    } else {
        prompt.clone()
    };
    let text = format!("{text}{}", " ".repeat(iw.saturating_sub(dwidth(&text))));
    let spans = [
        (2, 1, pal.key),
        (
            3,
            iw.saturating_sub(3),
            pal.pop.add_modifier(Modifier::BOLD),
        ),
        (cur, iw.saturating_sub(cur), pal.dim),
    ];
    let spans = if input.is_empty() {
        &spans[..]
    } else {
        &spans[..2]
    };
    line(buf, x + 1, 2, iw, &text, pal.pop, spans);
    if items.is_empty() {
        line(
            buf,
            x + 1,
            4,
            iw,
            "  no matching command",
            pal.dim.patch(pal.pop),
            &[],
        );
    }
    const KEY_W: usize = 8;
    const GROUP_W: usize = 6;
    // Cursor bar, group, label, keys, each with a gap so the eye can follow a column.
    let room = iw.saturating_sub(3 + GROUP_W + 2 + KEY_W + 2);
    for (i, a) in items.iter().skip(top).take(rows).enumerate() {
        let on = top + i == sel;
        let label = fit(a.label, room);
        let keys = a.keys_label();
        let label_at = 3 + GROUP_W + 2;
        let text = format!(
            " {} {:<GROUP_W$}  {label}{} {keys:>KEY_W$}  ",
            if on { "\u{258c}" } else { " " },
            a.group,
            " ".repeat(room - dwidth(label)),
        );
        let key_at = label_at + room + 1 + KEY_W.saturating_sub(dwidth(&keys));
        let mut spans: Vec<Span> = vec![
            (1, 1, pal.key),
            (3, GROUP_W, pal.dim),
            (key_at, dwidth(&keys), pal.key),
        ];
        let hl = pal.key.add_modifier(Modifier::UNDERLINED);
        for c in hit_chars(label, &query) {
            let col = label_at + dwidth(&label.chars().take(c).collect::<String>());
            spans.push((col, 1, hl));
        }
        let base = if on { pal.sel } else { pal.pop };
        line(buf, x + 1, 4 + i, iw, &text, base, &spans);
    }
    let hint = " \u{2191}\u{2193} move  \u{21b5} run  esc close ";
    put(buf, x + 2, 4 + rows, hint, pal.dim.patch(pal.pop));
    let count = format!(" {}/{} ", items.len(), total);
    if dwidth(&count) + dwidth(hint) + 6 <= w {
        put(
            buf,
            x + w - 2 - dwidth(&count),
            4 + rows,
            &count,
            pal.dim.patch(pal.pop),
        );
    }
    Some(((x + 1 + cur).min(sw - 1) as u16, 2))
}

fn app_scope(app: &App) -> Scope {
    match app.m.mode {
        Mode::List => Scope::List,
        Mode::Done => Scope::Done,
    }
}

impl App<'_> {
    /// Draws into `buf` and returns where the terminal cursor goes: the end of the input row, else nowhere.
    pub fn draw_buf(&mut self, buf: &mut Buffer, area: Rect) -> Option<(u16, u16)> {
        self.size = (area.width, area.height);
        let (w, h) = (area.width as usize, area.height as usize);
        let list_h = self.list_h();
        let foot = h.saturating_sub(1);
        if let Overlay::Help(top) = self.m.overlay {
            let pal = self.pal.clone();
            for (i, l) in actions::help().iter().skip(top).take(h).enumerate() {
                let st = if l.starts_with(' ') || l.is_empty() {
                    Style::new()
                } else {
                    pal.title
                };
                put(buf, 0, i, l, st);
            }
            return None;
        }
        self.sync_extra();
        let msg = self.m.msg.take();
        let prompting = matches!(self.m.overlay, Overlay::Category | Overlay::Input { .. });
        let footer = |app: &App, buf: &mut Buffer, text: &str| match &msg {
            _ if prompting => {}
            Some(m) => bar(buf, app, foot, m, Bar::Plain),
            None => bar(buf, app, foot, text, Bar::Keys),
        };
        if matches!(self.m.overlay, Overlay::Detail) {
            bar(buf, self, 0, "detail", Bar::Head);
            detail_pane(buf, self, 1, w.saturating_sub(2), list_h);
            boxed(buf, self, 1, 0, list_h, w, "detail");
            footer(self, buf, "^d/^u scroll  q/esc close");
        } else if self.m.mode == Mode::Done {
            let split = self.split_on();
            let lw = if split { w * 2 / 5 } else { w };
            draw_done(buf, self, lw, list_h);
            if split && !self.m.done.is_empty() {
                detail_pane(buf, self, lw + 1, w.saturating_sub(lw + 2), list_h);
                boxed(buf, self, 1, lw, list_h, w - lw, "detail");
            }
            footer(self, buf, &actions::footer(Scope::Done, w));
        } else {
            let split = self.split_on();
            let lw = if split { w * 2 / 5 } else { w };
            bar(buf, self, 0, &header(self), Bar::Head);
            draw_list(buf, self, lw, list_h);
            if split && !self.m.rows.is_empty() {
                detail_pane(buf, self, lw + 1, w.saturating_sub(lw + 2), list_h);
            }
            boxed(buf, self, 1, 0, list_h, lw, "tasks");
            if split {
                boxed(buf, self, 1, lw, list_h, w - lw, "detail");
            }
            footer(self, buf, &actions::footer(Scope::List, w));
        }
        if matches!(self.m.overlay, Overlay::Palette { .. }) {
            return draw_palette(buf, self);
        }
        if let Overlay::Pick { multi, .. } = self.m.overlay {
            let foot_text = if multi {
                "j/k ^n/^p move  space mark  enter confirm  esc cancel"
            } else {
                "j/k ^n/^p move  enter select  esc cancel"
            };
            bar(buf, self, foot, foot_text, Bar::Keys);
            draw_pick(buf, self);
            return None;
        }
        match &self.m.overlay {
            Overlay::Category => {
                let t = "category: [f]eat  [x] fix  [c]hore  [r]efactor  (any other key cancels)";
                line(
                    buf,
                    0,
                    foot,
                    w,
                    t,
                    Style::new().add_modifier(Modifier::BOLD),
                    &[],
                );
            }
            Overlay::Input { label, text, .. } => {
                let s = clean(&format!("{label}{text}"));
                let lw = dwidth(&clean(label));
                line(buf, 0, foot, w, &s, Style::new(), &[(0, lw, self.pal.key)]);
                return Some((dwidth(&s).min(w.saturating_sub(1)) as u16, foot as u16));
            }
            _ => {}
        }
        None
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let area = f.area();
        if let Some(pos) = self.draw_buf(f.buffer_mut(), area) {
            f.set_cursor_position(pos);
        }
        self.dirty = false;
    }
}
