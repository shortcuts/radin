use super::actions::{self, Scope};
use super::app::App;
use super::detail::{run_glyph, Tone};
use super::model::{pick_hits, DoneRow, Mode, Overlay, Row};
use super::text::{clean, dwidth, elide, ellipsize, MdStyle};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::Frame;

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
    for cx in x..x + w {
        buf[(cx as u16, y as u16)].reset();
    }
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

/// The list gets 55% so wrapped titles stay readable; detail prose wraps cheaply.
fn list_width(w: usize, split: bool) -> usize {
    if split {
        w * 11 / 20
    } else {
        w
    }
}

fn bar(buf: &mut Buffer, app: &App, y: usize, text: &str, mode: Bar) {
    let text = &ellipsize(text, app.size.0 as usize);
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

/// A rounded border around the `h` content rows below `top`, `w` columns wide from `x`, its title set into the top edge and `pos` into the bottom one.
#[allow(clippy::too_many_arguments)]
fn boxed(
    buf: &mut Buffer,
    app: &App,
    top: usize,
    x: usize,
    h: usize,
    w: usize,
    title: &str,
    pos: &str,
) {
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
    let pw = dwidth(pos) + 2;
    if !pos.is_empty() && pw + 3 <= w {
        put(
            buf,
            x + w - 2 - pw,
            top + h + 1,
            &format!(" {pos} "),
            app.pal.dim,
        );
    }
}

fn header(app: &App) -> String {
    let m = &app.m;
    let yn = |v: Option<bool>| match v {
        None => "?",
        Some(true) => "yes",
        Some(false) => "no",
    };
    let mut h = format!("radin backlog  {} task(s)", m.tasks.len());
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

/// Cursor bar, glyph and a gap come before the tree guide.
const PRE: usize = 3;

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

/// A tree guide cut to `width` columns, so a long dependency chain leaves room for its titles. The outer levels stay aligned with the rows above, and the row keeps its own branch.
fn cap_guide(guide: &str, width: usize) -> String {
    let levels: Vec<char> = guide.chars().collect();
    let keep = (width / 3).max(1) * 3;
    if levels.len() <= keep {
        return guide.to_string();
    }
    let (outer, own) = (&levels[..keep - 3], &levels[levels.len() - 3..]);
    outer.iter().chain(own).collect()
}

/// Scrolls so the selected row is on screen; every row is one line.
fn clamp_top(app: &App, h: usize) -> usize {
    let sel = app.m.sel;
    app.m.top.min(sel).max((sel + 1).saturating_sub(h))
}

fn draw_list(buf: &mut Buffer, app: &mut App, lw: usize, list_h: usize) {
    let iw = lw.saturating_sub(2);
    app.m.top = clamp_top(app, list_h);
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
    for i in app.m.top..app.m.rows.len() {
        if used >= list_h {
            break;
        }
        let on = i == app.m.sel;
        let base = if on { pal.sel } else { Style::new() };
        let cursor = if on { "\u{258c}" } else { " " };
        let ti = match &app.m.rows[i] {
            Row::Epic(e) => {
                let filtering = !app.m.search.trim().is_empty();
                let mark = if app.m.collapsed.contains(e) && !filtering {
                    "\u{25b8}"
                } else {
                    "\u{25be}"
                };
                let total = app.m.kids(e);
                let count = if total == 0 {
                    "empty".to_string()
                } else if !filtering {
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
                // The count stays on screen: a long name gives way first.
                let name = ellipsize(&clean(e), iw.saturating_sub(5 + dwidth(&count)));
                let after = app.m.epic_deps(e);
                let after = if after.is_empty() {
                    String::new()
                } else {
                    format!("  after {}", after.replace(',', ", "))
                };
                let text = ellipsize(&format!("{cursor}{mark} {name}  {count}{after}"), iw);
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
                        (name_end, dwidth(&text).saturating_sub(name_end), pal.dim),
                    ],
                );
                used += 1;
                continue;
            }
            Row::Task(ti) => *ti,
        };
        let t = &app.m.tasks[ti];
        let (glyph, gstyle) = status_glyph(app, t);
        let guide = cap_guide(&app.m.tree[i].0, iw / 4);
        let gw = dwidth(&guide);
        let avail = iw.saturating_sub(PRE + gw).max(8);
        let title = ellipsize(&clean(&t.title), avail);
        let text = format!("{cursor}{glyph} {guide}{title}");
        let mut spans = vec![(0, 1, pal.key), (1, 1, gstyle), (PRE, gw, pal.dim)];
        // "Reco:" repeats down a column; dimming it lets the part that differs read first.
        if let Some(n) = title.find(": ").filter(|&n| dwidth(&title[..n]) <= 20) {
            spans.push((PRE + gw, dwidth(&title[..=n]), pal.dim));
        }
        line(buf, 1, 2 + used, iw, &text, base, &spans);
        used += 1;
    }
}

/// Returns the visible lines as `1-5/64` when the text is longer than the pane.
fn detail_pane(buf: &mut Buffer, app: &mut App, x: usize, width: usize, h: usize) -> String {
    // One blank column each side keeps the text off the border.
    let (x, width) = (x + 1, width.saturating_sub(2));
    app.m.sync_det_scroll();
    let pal = app.pal.clone();
    let color = pal.color;
    let n = app.m.detail(width).len();
    app.m.det_top = app.m.det_top.min(n.saturating_sub(h));
    let top = app.m.det_top;
    for (i, l) in app.m.detail(width)[top..].iter().take(h).enumerate() {
        let y = 2 + i;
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
    if n > h {
        format!("{}-{}/{n}", top + 1, top + h)
    } else {
        String::new()
    }
}

/// `3/21`, or nothing for an empty list.
fn place(sel: usize, n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        format!("{}/{n}", sel + 1)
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
            &ellipsize(&clean(r), lw.saturating_sub(2)),
            base,
            &[span],
        );
    }
    boxed(buf, app, 1, 0, list_h, lw, "done", &place(sel, n));
}

/// A picker as a box over the frame, sized to its rows, with the selected row marked and the scroll position in the bottom edge. Returns the cursor cell while the filter takes letters.
fn draw_pick(buf: &mut Buffer, app: &mut App) -> Option<(u16, u16)> {
    let (sw, sh) = (app.size.0 as usize, app.size.1 as usize);
    let pal = app.pal.clone();
    let Overlay::Pick {
        title,
        multi,
        items,
        query,
        typing,
        marked,
        sel,
        top,
        ..
    } = &mut app.m.overlay
    else {
        return None;
    };
    let typing = *typing;
    // The filter row and the rule under it.
    let head = if typing || !query.is_empty() { 2 } else { 0 };
    // Sized to every item, so the box holds still while the filter changes.
    let rows = items.len().max(1).min(sh.saturating_sub(5 + head));
    if rows == 0 || sw < 12 {
        return None;
    }
    if *sel < *top {
        *top = *sel;
    }
    if *sel >= *top + rows {
        *top = *sel + 1 - rows;
    }
    let hits = pick_hits(items, query);
    let (title, multi, sel, top, n) = (clean(title), *multi, *sel, *top, items.len());
    let mark_w = if multi { 4 } else { 0 };
    let widest = items.iter().map(|(_, l)| dwidth(l)).max().unwrap_or(0);
    let w = (widest + mark_w + 6)
        .max(dwidth(&title) + 6)
        .max(30)
        .min(sw.saturating_sub(4).max(12));
    let iw = w - 2;
    let x = (sw - w) / 2;
    let filter = elide(&clean(&format!("   / {query}")), iw.saturating_sub(1));
    let lines: Vec<(String, bool)> = hits
        .iter()
        .skip(top)
        .take(rows)
        .map(|&i| {
            let (v, l) = &items[i];
            let tick = match (multi, marked.contains(v)) {
                (false, _) => "",
                (true, true) => "[x] ",
                (true, false) => "[ ] ",
            };
            (clean(&format!("{tick}{l}")), marked.contains(v))
        })
        .collect();
    let pos = if head > 0 {
        let at = if hits.is_empty() { 0 } else { sel + 1 };
        format!("{at}/{} of {n}", hits.len())
    } else if n > rows {
        place(sel, n)
    } else {
        String::new()
    };
    boxed(buf, app, 1, x, rows + head, w, &title, &pos);
    if head > 0 {
        line(buf, x + 1, 2, iw, &filter, Style::new(), &[(3, 1, pal.key)]);
        let rule = format!("\u{251c}{}\u{2524}", "\u{2500}".repeat(iw));
        put(buf, x, 3, &rule, pal.border);
    }
    for i in 0..rows {
        let y = 2 + head + i;
        let Some((l, on_mark)) = lines.get(i) else {
            let none = if i == 0 { "   no match" } else { "" };
            line(buf, x + 1, y, iw, none, pal.dim, &[]);
            continue;
        };
        let on = top + i == sel;
        let body = ellipsize(l, iw.saturating_sub(3));
        let text = format!(" {} {body}", if on { "\u{258c}" } else { " " });
        let mut spans: Vec<Span> = vec![(1, 1, pal.key)];
        if *on_mark {
            spans.push((3, 3, pal.key));
        }
        let base = if on { pal.sel } else { Style::new() };
        line(buf, x + 1, y, iw, &text, base, &spans);
    }
    typing.then(|| ((x + 1 + dwidth(&filter)) as u16, 2))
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
    boxed(buf, app, 1, x, rows + 2, w, "commands", "");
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
        let label = &ellipsize(a.label, room);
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
            let pos = detail_pane(buf, self, 1, w.saturating_sub(2), list_h);
            boxed(buf, self, 1, 0, list_h, w, "detail", &pos);
            footer(self, buf, "^d/^u scroll  q/esc close");
        } else if self.m.mode == Mode::Done {
            let split = self.split_on();
            let lw = list_width(w, split);
            draw_done(buf, self, lw, list_h);
            if split && !self.m.done.is_empty() {
                let pos = detail_pane(buf, self, lw + 1, w.saturating_sub(lw + 2), list_h);
                boxed(buf, self, 1, lw, list_h, w - lw, "detail", &pos);
            }
            footer(self, buf, &actions::footer(Scope::Done, w));
        } else {
            let split = self.split_on();
            let lw = list_width(w, split);
            bar(buf, self, 0, &header(self), Bar::Head);
            draw_list(buf, self, lw, list_h);
            let mut pos = String::new();
            if split && !self.m.rows.is_empty() {
                pos = detail_pane(buf, self, lw + 1, w.saturating_sub(lw + 2), list_h);
            }
            let at = place(self.m.sel, self.m.rows.len());
            boxed(buf, self, 1, 0, list_h, lw, "tasks", &at);
            if split {
                boxed(buf, self, 1, lw, list_h, w - lw, "detail", &pos);
            }
            footer(self, buf, &actions::footer(Scope::List, w));
        }
        if matches!(self.m.overlay, Overlay::Palette { .. }) {
            return draw_palette(buf, self);
        }
        if let Overlay::Pick { multi, typing, .. } = self.m.overlay {
            let foot_text = match (typing, multi) {
                (true, _) => "^n/^p move  enter keep filter  esc clear filter",
                (false, true) => "j/k ^n/^p move  / filter  space mark  enter confirm  esc cancel",
                (false, false) => "j/k ^n/^p move  / filter  enter select  esc cancel",
            };
            bar(buf, self, foot, foot_text, Bar::Keys);
            return draw_pick(buf, self);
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
                // The last column is the cursor's.
                let s = elide(&clean(&format!("{label}{text}")), w.saturating_sub(1));
                let lw = dwidth(&s).saturating_sub(dwidth(&clean(text)));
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
