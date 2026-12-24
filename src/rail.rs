//! The look of `install`, `update`, `doctor` and `uninstall` on a terminal: one line joins every step, and the running step redraws in place.
//! Each block starts with its own `│` line, so whatever prints last needs no trailing one.
use crate::tui::text::{clean, dwidth, ellipsize, wrap_at};
use crate::Out;
use std::io::{IsTerminal, Read, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const TICK: Duration = Duration::from_millis(80);
/// Tells the binary that `radin update` starts that the rail is already open.
pub const OPEN_ENV: &str = "RADIN_RAIL";

type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Clone, Copy, Default)]
pub struct Paint {
    attrs: bool,
    color: bool,
    rich: bool,
}

impl Paint {
    pub fn new(tty: bool, env: Env) -> Paint {
        let set = |k: &str| env(k).filter(|v| !v.is_empty());
        let attrs = tty && !dumb(env);
        Paint {
            attrs,
            color: attrs && set("NO_COLOR").is_none(),
            rich: set("COLORTERM").is_some() || set("TERM").is_some_and(|t| t.contains("256")),
        }
    }

    /// `NO_COLOR` keeps bold and dim, as the TUI does.
    pub fn paint(&self, code: &str, text: &str) -> String {
        let code = match code {
            _ if !self.attrs || text.is_empty() => return text.to_string(),
            _ if self.color => code,
            c if c == "1" || c.starts_with("1;") => "1",
            "2" => "2",
            _ => return text.to_string(),
        };
        format!("\x1b[{code}m{text}\x1b[0m")
    }
    pub fn bold(&self, t: &str) -> String {
        self.paint("1", t)
    }
    pub fn dim(&self, t: &str) -> String {
        self.paint("2", t)
    }
    pub fn red(&self, t: &str) -> String {
        self.paint("31", t)
    }
    pub fn green(&self, t: &str) -> String {
        self.paint("32", t)
    }
    pub fn yellow(&self, t: &str) -> String {
        self.paint("33", t)
    }
    pub fn blue(&self, t: &str) -> String {
        self.paint(if self.rich { "38;5;75" } else { "36" }, t)
    }

    pub fn bar(&self) -> String {
        self.dim("│")
    }
    pub fn head(&self, name: &str) -> String {
        format!(
            "{}  🐀 {} {}",
            self.dim("┌"),
            self.bold(name),
            self.dim(env!("CARGO_PKG_VERSION"))
        )
    }
    fn under(&self, text: &str) -> String {
        format!("{}  {text}", self.bar())
    }
    /// A mark and its text, wrapped so that every line keeps the rail.
    fn node(&self, mark: &str, text: &str) -> String {
        format!("{mark}  {}", self.wrap(text))
    }
    fn wrap(&self, text: &str) -> String {
        let (mut rest, mut lines) = (text, vec![]);
        loop {
            let at = wrap_at(rest, width().saturating_sub(4).max(20));
            lines.push(&rest[..at]);
            rest = rest[at..].trim_start();
            if rest.is_empty() {
                return lines.join(&format!("\n{}  ", self.bar()));
            }
        }
    }
}

fn dumb(env: Env) -> bool {
    env("TERM").is_some_and(|t| t == "dumb")
}

/// Whether stdout takes a frame that redraws in place.
pub fn live(env: Env) -> bool {
    std::io::stdout().is_terminal() && !dumb(env)
}

pub fn width() -> usize {
    crossterm::terminal::size().map_or(80, |(w, _)| (w as usize).max(24))
}

pub fn secs(d: Duration) -> String {
    match d.as_secs() {
        0..=9 => format!("{:.1}s", d.as_secs_f64()),
        s @ 10..=59 => format!("{s}s"),
        s => format!("{}m {:02}s", s / 60, s % 60),
    }
}

/// Program output without escape sequences or control bytes.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            out.push(c);
        } else if it.next_if_eq(&'[').is_some() {
            it.by_ref().find(|c| ('@'..='~').contains(c));
        } else {
            it.next();
        }
    }
    clean(&out).trim().to_string()
}

/// Runs `cmd` with stdin closed and passes each line of its stdout to `on` as it arrives. Returns success and the whole text.
pub fn stream(cmd: &mut Command, on: &dyn Fn(&str)) -> (bool, String) {
    let mut child = match cmd.stdin(Stdio::null()).stdout(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => return (false, e.to_string()),
    };
    let (mut all, mut line, mut buf) = (vec![], vec![], [0u8; 4096]);
    let mut out = child.stdout.take().unwrap();
    while let Ok(n @ 1..) = out.read(&mut buf) {
        all.extend_from_slice(&buf[..n]);
        for b in &buf[..n] {
            // Progress bars rewrite a line with `\r`.
            if matches!(b, b'\n' | b'\r') {
                on(&String::from_utf8_lossy(&line));
                line.clear();
            } else {
                line.push(*b);
            }
        }
    }
    let ok = child.wait().is_ok_and(|s| s.success());
    (ok, String::from_utf8_lossy(&all).into_owned())
}

struct Row {
    name: String,
    tail: String,
    /// `None` waits, `Some(None)` runs, `Some(Some(ok))` is over.
    state: Option<Option<bool>>,
    t0: Instant,
    took: Duration,
}

struct Step {
    label: String,
    t0: Instant,
    rows: Vec<Row>,
    notes: Vec<String>,
}

#[derive(Default)]
struct St {
    step: Option<Step>,
    id: usize,
    drawn: usize,
}

#[derive(Clone)]
pub struct Rail {
    pub paint: Paint,
    st: Arc<Mutex<St>>,
}

extern "C" fn on_signal(sig: libc::c_int) {
    let show = b"\x1b[?25h\n";
    unsafe {
        libc::write(1, show.as_ptr().cast(), show.len());
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

fn frame(p: &Paint, s: &Step, w: usize, h: usize) -> Vec<String> {
    let spin = |t: Instant| {
        let i = t.elapsed().as_millis() / TICK.as_millis();
        p.blue(FRAMES[i as usize % FRAMES.len()])
    };
    let took = secs(s.t0.elapsed());
    let label = p.bold(&ellipsize(&s.label, w.saturating_sub(24)));
    let bar = p.bar();
    if s.rows.is_empty() {
        return vec![
            bar,
            format!("{}  {label}  {}", spin(s.t0), p.dim(&took)),
            p.dim("└"),
        ];
    }
    let done = s.rows.iter().filter(|r| r.state == Some(Some(true)));
    let count = format!("{} of {}", done.count(), s.rows.len());
    let mut out = vec![
        bar,
        format!(
            "{}  {label}  {}",
            p.blue("◆"),
            p.dim(&format!("{count}   {took}"))
        ),
    ];
    let mut shown: Vec<&Row> = s.rows.iter().filter(|r| r.state.is_some()).collect();
    // A frame taller than the screen cannot be redrawn in place, so the oldest finished rows go first.
    while shown.len() + 5 > h {
        let Some(i) = shown.iter().position(|r| r.state != Some(None)) else {
            shown.truncate(h.saturating_sub(5));
            break;
        };
        shown.remove(i);
    }
    let col = s.rows.iter().map(|r| dwidth(&r.name)).max().unwrap_or(0);
    let col = col.min(w.saturating_sub(16));
    for r in shown {
        let (mark, tail) = match r.state {
            Some(Some(true)) => (p.green("✓"), secs(r.took)),
            Some(Some(false)) => (p.yellow("!"), secs(r.took)),
            _ => (spin(r.t0), r.tail.clone()),
        };
        let name = ellipsize(&r.name, col);
        let pad = " ".repeat(col - dwidth(&name) + 2);
        let tail = p.dim(&ellipsize(&tail, w.saturating_sub(col + 8)));
        out.push(format!("{}  {mark} {name}{pad}{tail}", p.blue("│")));
    }
    let waiting = s.rows.iter().filter(|r| r.state.is_none()).count();
    let foot = if waiting > 0 {
        format!("  {waiting} waiting")
    } else {
        String::new()
    };
    out.push(format!("{}{}", p.blue("└"), p.dim(&foot)));
    out
}

impl Rail {
    pub fn new(paint: Paint) -> Rail {
        Rail {
            paint,
            st: Arc::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn print(&self, text: &str) {
        println!("{text}");
    }

    fn draw(&self, st: &mut St) {
        let Some(s) = &st.step else { return };
        let (w, h) = crossterm::terminal::size().unwrap_or((80, 24));
        let lines = frame(&self.paint, s, (w as usize).max(24), h as usize);
        let up = if st.drawn > 0 {
            format!("\x1b[{}A", st.drawn)
        } else {
            String::new()
        };
        let mut o = std::io::stdout().lock();
        let body = lines.join("\x1b[K\r\n");
        let _ = write!(o, "\x1b[?2026h{up}\r{body}\x1b[K\r\n\x1b[J\x1b[?2026l");
        let _ = o.flush();
        st.drawn = lines.len();
    }

    /// Opens a step and redraws it until it ends.
    pub fn begin(&self, label: &str) {
        for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            unsafe { libc::signal(sig, on_signal as extern "C" fn(libc::c_int) as usize) };
        }
        print!("\x1b[?25l");
        let mut st = self.lock();
        st.id += 1;
        let id = st.id;
        st.step = Some(Step {
            label: label.into(),
            t0: Instant::now(),
            rows: vec![],
            notes: vec![],
        });
        self.draw(&mut st);
        drop(st);
        let me = self.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(TICK);
            let mut st = me.lock();
            if st.id != id || st.step.is_none() {
                return;
            }
            me.draw(&mut st);
        });
    }

    /// Erases the running step and hands it back.
    fn take(&self) -> Option<Step> {
        let mut st = self.lock();
        let step = st.step.take()?;
        print!("\x1b[{}A\r\x1b[J\x1b[?25h", std::mem::take(&mut st.drawn));
        let _ = std::io::stdout().flush();
        Some(step)
    }

    /// Ends the step: `label` replaces its name, and its notes follow.
    pub fn finish(&self, label: &str, ok: bool) {
        let Some(s) = self.take() else { return };
        let p = &self.paint;
        let mark = if ok { p.green("◇") } else { p.red("■") };
        let count = match s.rows.len() {
            0 => String::new(),
            n => {
                let done = s.rows.iter().filter(|r| r.state == Some(Some(true)));
                format!("{} of {n}   ", done.count())
            }
        };
        let took = p.dim(&format!("{count}{}", secs(s.t0.elapsed())));
        let label = if ok { label } else { &s.label };
        self.print(&format!("{}\n{mark}  {label}  {took}", p.bar()));
        for n in s.notes {
            self.print(&n);
        }
    }

    pub fn clear(&self) {
        self.take();
    }

    /// Queues text until the step ends, because the redraw owns the screen; prints it at once outside a step.
    fn note(&self, text: String) {
        match &mut self.lock().step {
            Some(s) => s.notes.push(text),
            None => self.print(&text),
        }
    }
    pub fn under(&self, text: &str) {
        self.note(self.paint.under(text));
    }
    pub fn under_wrapped(&self, text: &str) {
        self.under(&self.paint.wrap(text));
    }
    pub fn warn(&self, text: &str) {
        let p = &self.paint;
        self.note(format!("{}\n{}", p.bar(), p.node(&p.yellow("▲"), text)));
    }
    pub fn error(&self, text: &str) {
        let p = &self.paint;
        self.note(format!("{}\n{}", p.bar(), p.node(&p.red("■"), text)));
    }
    /// The last lines a failed command printed.
    pub fn log(&self, text: &str) {
        let lines: Vec<String> = text.split(['\n', '\r']).map(plain).collect();
        let lines: Vec<&String> = lines.iter().filter(|l| !l.is_empty()).collect();
        for l in &lines[lines.len().saturating_sub(3)..] {
            self.under(&self.paint.dim(&ellipsize(l, width() - 4)));
        }
    }

    pub fn plan(&self, names: Vec<String>) {
        if let Some(s) = &mut self.lock().step {
            s.rows.extend(names.into_iter().map(|name| Row {
                name,
                tail: String::new(),
                state: None,
                t0: Instant::now(),
                took: Duration::ZERO,
            }));
        }
    }
    /// The row `name` started last. Two hosts can install a tool of the same name.
    fn row(&self, name: &str, f: impl FnOnce(&mut Row)) {
        let mut st = self.lock();
        let rows = st.step.iter_mut().flat_map(|s| &mut s.rows);
        if let Some(r) = rows.rev().find(|r| r.name == name && r.state.is_some()) {
            f(r);
        }
    }
    pub fn start(&self, name: &str) {
        let mut st = self.lock();
        let Some(s) = &mut st.step else { return };
        let running = |r: &Row| r.name == name && r.state == Some(None);
        if s.rows.iter().any(running) {
            return;
        }
        let next = |r: &&mut Row| r.name == name && r.state.is_none();
        if let Some(r) = s.rows.iter_mut().find(next) {
            r.t0 = Instant::now();
            r.state = Some(None);
        }
    }
    pub fn tail(&self, name: &str, line: &str) {
        let line = plain(line);
        if !line.is_empty() {
            self.row(name, |r| r.tail = line);
        }
    }
    /// A later verdict on a finished row keeps its first duration.
    pub fn done(&self, name: &str, ok: bool) {
        self.row(name, |r| {
            if r.state == Some(None) {
                r.took = r.t0.elapsed();
            }
            r.state = Some(Some(ok));
        });
    }
}

/// Runs a subcommand that returns its whole report. On a terminal a spinner covers the wait and the report is drawn on the rail; elsewhere the text stays as it is.
pub fn show(
    is_tty: bool,
    env: Env,
    name: &str,
    wait: &str,
    full: bool,
    f: impl FnOnce() -> Out,
) -> Out {
    if !is_tty || !live(env) {
        return f();
    }
    let rail = Rail::new(Paint::new(true, env));
    rail.begin(wait);
    let (code, out, err) = f();
    rail.clear();
    if out.is_empty() {
        return (code, out, err);
    }
    let home = env("HOME").unwrap_or_default();
    (
        code,
        report(&rail.paint, name, &out, code == 0, full, &home),
        err,
    )
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Level {
    Good,
    Warn,
    Bad,
}

fn level(item: &str) -> Level {
    match item.split_whitespace().next().unwrap_or("") {
        "MISSING" | "INVALID" => Level::Bad,
        "NOTE" | "KEPT" | "SKIPPED" => Level::Warn,
        _ if item.contains("  not ") || item.contains("  disabled ") => Level::Warn,
        _ => Level::Good,
    }
}

/// A plain report as rail steps. A group with no problem takes one line; `full` and the "Left untouched" group list every item.
fn report(p: &Paint, name: &str, text: &str, ok: bool, full: bool, home: &str) -> String {
    let short = |s: &str| {
        if home.is_empty() {
            s.to_string()
        } else {
            s.replace(home, "~")
        }
    };
    let mut groups: Vec<(&str, Vec<&str>)> = vec![];
    let mut closing = vec![];
    // The first two lines are the title and its underline.
    for l in text.lines().skip(2).filter(|l| !l.trim().is_empty()) {
        // A nested command reports without the indent.
        let item = l
            .strip_prefix("  ")
            .or_else(|| l.starts_with("REMOVED ").then_some(l));
        if let Some(item) = item {
            match groups.last_mut() {
                Some(g) => g.1.push(item.trim()),
                None => closing.push(item.trim()),
            }
        } else if let Some(title) = l.strip_suffix(':') {
            groups.push((title, vec![]));
        } else {
            closing.push(l);
        }
    }
    let mut out = format!("{}\n{}\n", p.head(name), p.bar());
    for (title, items) in groups.iter().filter(|g| !g.1.is_empty()) {
        let worst = items
            .iter()
            .map(|i| level(i))
            .fold(Level::Good, |a, b| if b > a { b } else { a });
        let all = full || *title == "Left untouched";
        let mark = match worst {
            Level::Bad => p.red("■"),
            Level::Warn if *title != "Left untouched" => p.yellow("▲"),
            _ => p.green("◇"),
        };
        let good = items.iter().filter(|i| level(i) == Level::Good).count();
        let count = if good == items.len() || *title == "Left untouched" {
            items.len().to_string()
        } else {
            format!("{good} of {}", items.len())
        };
        let (head, path) = match title.split_once(" (") {
            Some((h, rest)) => (h, short(rest.trim_end_matches(')'))),
            None => (*title, String::new()),
        };
        let info = [count, path].join("  ");
        out += &format!("{mark}  {head}  {}\n", p.dim(info.trim_end()));
        for i in items.iter().filter(|i| all || level(i) != Level::Good) {
            let words: Vec<&str> = i.split_whitespace().collect();
            out += &format!("{}  {}\n", p.bar(), p.wrap(&short(&words.join(" "))));
        }
    }
    let mark = if ok { p.green("◇") } else { p.red("■") };
    out += &format!(
        "{}\n{}\n",
        p.bar(),
        p.node(&mark, &short(&closing.join(" ")))
    );
    if !ok && name == "radin doctor" {
        out += &format!("{}  Repair with {}\n", p.bar(), p.blue("radin update"));
    }
    out + &p.dim("└") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passing_group_takes_one_line_and_a_problem_opens_its_group() {
        let text = "radin doctor\n============\n\nSkills (/h/.claude/skills):\n  OK       a\n  OK       b\n\nLib (/h/lib):\n\nHooks:\n  OK       x\n  MISSING  y\n\nTools:\n  rtk                  found\n  fff                  not found\n\n1 check(s) failed.\n";
        let got = report(&Paint::default(), "radin doctor", text, false, false, "/h");
        let body = got.split_once('\n').unwrap().1;
        assert_eq!(
            body,
            "│\n◇  Skills  2  ~/.claude/skills\n■  Hooks  1 of 2\n│  MISSING y\n▲  Tools  1 of 2\n│  fff not found\n│\n■  1 check(s) failed.\n│  Repair with radin update\n└\n"
        );
    }

    #[test]
    fn a_full_report_lists_every_item() {
        let text = "radin uninstall\n===============\n(dry run: nothing changes)\n\nFiles:\n  WOULD REMOVE a\n  WOULD REMOVE b\n\nDry run done.\n";
        let got = report(&Paint::default(), "radin uninstall", text, true, true, "/h");
        assert!(
            got.contains("◇  Files  2\n│  WOULD REMOVE a\n│  WOULD REMOVE b\n"),
            "{got}"
        );
    }

    #[test]
    fn a_frame_never_outgrows_the_screen_and_keeps_the_running_row() {
        let row = |i: usize, state| Row {
            name: format!("tool-{i}"),
            tail: "x".repeat(300),
            state,
            t0: Instant::now(),
            took: Duration::ZERO,
        };
        let mut rows: Vec<Row> = (0..30).map(|i| row(i, Some(Some(true)))).collect();
        rows.push(row(30, Some(None)));
        rows.push(row(31, None));
        let s = Step {
            label: "Tools".into(),
            t0: Instant::now(),
            rows,
            notes: vec![],
        };
        let f = frame(&Paint::default(), &s, 40, 12);
        assert!(f.len() < 12 && f.iter().all(|l| dwidth(l) < 40), "{f:#?}");
        assert!(f.iter().any(|l| l.contains("tool-30")));
        assert_eq!(f.last().unwrap(), "└  1 waiting");
    }

    #[test]
    fn command_output_loses_its_escapes() {
        assert_eq!(
            plain("\x1b[1;32m==>\x1b[0m Pouring\trtk\x1b[K "),
            "==> Pouring rtk"
        );
    }

    #[test]
    fn no_color_keeps_bold_and_drops_every_color() {
        let env = |k: &str| (k == "NO_COLOR").then(|| "1".to_string());
        let p = Paint::new(true, &env);
        assert_eq!(p.paint("1;35", "x"), "\x1b[1mx\x1b[0m");
        assert_eq!((p.red("x"), p.blue("x")), ("x".into(), "x".into()));
    }
}
