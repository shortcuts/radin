use super::ui::RAT;
use crate::rail::{width, Paint};
use crate::tui::text::{dwidth, ellipsize};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal;
use std::collections::VecDeque;
use std::io::{self, BufRead, Write};

pub enum Answer<T> {
    Value(T),
    Back,
}

pub struct Abort;

/// Where answers come from: the terminal, or the lines piped to stdin.
pub struct Input {
    pub tty: bool,
    queued: VecDeque<String>,
}

impl Input {
    pub fn new(tty: bool, stdin: &str) -> Input {
        Input {
            tty,
            queued: stdin.lines().map(str::to_string).collect(),
        }
    }

    fn line(&mut self) -> Option<String> {
        if !self.tty {
            return self.queued.pop_front();
        }
        let mut s = String::new();
        (io::stdin().lock().read_line(&mut s).ok()? > 0).then_some(s)
    }
}

struct Raw;

impl Raw {
    fn on() -> io::Result<Raw> {
        terminal::enable_raw_mode()?;
        eprint!("\x1b[?25l");
        Ok(Raw)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        eprint!("\x1b[?25h");
        let _ = terminal::disable_raw_mode();
    }
}

enum Key {
    Up,
    Down,
    Right,
    Back,
    Enter,
    Space,
    All,
    Digit(usize),
    Abort,
    Other,
}

fn read_key() -> io::Result<Key> {
    loop {
        let Event::Key(k) = event::read()? else {
            continue;
        };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        return Ok(match k.code {
            KeyCode::Char('c' | 'd') if ctrl => Key::Abort,
            KeyCode::Up | KeyCode::Char('k') => Key::Up,
            KeyCode::Down | KeyCode::Char('j') => Key::Down,
            KeyCode::Right => Key::Right,
            KeyCode::Left | KeyCode::Backspace | KeyCode::Delete | KeyCode::Char('b') => Key::Back,
            KeyCode::Enter => Key::Enter,
            KeyCode::Char(' ') => Key::Space,
            KeyCode::Char('a') => Key::All,
            KeyCode::Char(c @ '1'..='9') => Key::Digit(c as usize - '0' as usize),
            _ => Key::Other,
        });
    }
}

/// One question: `msg` and `opts` for the numbered prompt, the rest for the rail.
pub struct Ask<'a> {
    pub msg: &'a str,
    pub opts: &'a [String],
    /// 1-based position in `opts`.
    pub default: usize,
    pub label: &'a str,
    pub about: &'a str,
    /// Position in `opts`, name and hint, in the order the rail lists them.
    pub rows: Vec<(usize, String, &'a str)>,
}

struct Line {
    mark: String,
    name: String,
    hint: String,
}

/// Draws one open question and returns the lines it took.
fn draw(
    p: &Paint,
    e: &mut io::Stderr,
    up: usize,
    (label, about): (&str, &str),
    rows: &[Line],
    sel: usize,
    foot: &str,
) -> io::Result<usize> {
    let w = width();
    let bar = p.blue("│");
    let about = ellipsize(about, w.saturating_sub(dwidth(label) + 6));
    let mut out = vec![
        p.bar(),
        format!("{}  {}  {}", p.blue("◆"), p.bold(label), p.dim(&about)),
    ];
    for (i, l) in rows.iter().enumerate() {
        let room = w.saturating_sub(dwidth(&l.name) + 9);
        let (name, hint) = (&l.name, p.dim(&ellipsize(&l.hint, room)));
        let name = if i == sel { p.bold(name) } else { p.dim(name) };
        out.push(format!("{bar}  {} {name}  {hint}", l.mark));
    }
    out.push(format!("{}  {foot}", p.blue("└")));
    let back = if up > 0 {
        format!("\x1b[{up}A")
    } else {
        String::new()
    };
    write!(e, "{back}\r\x1b[J{}\r\n", out.join("\r\n"))?;
    e.flush()?;
    Ok(out.len())
}

fn erase(e: &mut io::Stderr, lines: usize) -> io::Result<()> {
    write!(e, "\x1b[{lines}A\r\x1b[J")?;
    e.flush()
}

fn keys(p: &Paint, first: &str, can_back: bool) -> String {
    let back = if can_back { "   ← back" } else { "" };
    p.dim(&format!("↑↓ move   {first}enter confirm{back}"))
}

fn pick_raw(p: &Paint, q: &Ask, can_back: bool) -> io::Result<Result<Answer<usize>, Abort>> {
    let n = q.rows.len();
    let mut sel = q.rows.iter().position(|r| r.0 == q.default).unwrap_or(0);
    let _guard = Raw::on()?;
    let mut e = io::stderr();
    let foot = keys(p, "", can_back);
    let mut up = 0;
    let out = loop {
        let rows: Vec<Line> = q
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| Line {
                mark: if i == sel {
                    p.blue("●")
                } else {
                    p.dim("○")
                },
                name: r.1.clone(),
                hint: r.2.into(),
            })
            .collect();
        up = draw(p, &mut e, up, (q.label, q.about), &rows, sel, &foot)?;
        match read_key()? {
            Key::Up => sel = (sel + n - 1) % n,
            Key::Down | Key::Right => sel = (sel + 1) % n,
            Key::Back if can_back => break Ok(Answer::Back),
            Key::Digit(d) if d <= n => sel = d - 1,
            Key::Enter => break Ok(Answer::Value(q.rows[sel].0)),
            Key::Abort => break Err(Abort),
            _ => {}
        }
    };
    erase(&mut e, up)?;
    Ok(out)
}

fn numbered(p: &Paint, inp: &mut Input, msg: &str, default: usize, opts: &[String]) -> usize {
    eprintln!("{}", p.yellow(&format!("{RAT} {msg}")));
    for (i, o) in opts.iter().enumerate() {
        let n = p.bold(&(i + 1).to_string());
        if i + 1 == default {
            eprintln!("  {n}) {o} {}", p.dim("(default)"));
        } else {
            eprintln!("  {n}) {o}");
        }
    }
    eprint!(
        "{} ",
        p.yellow(&format!("{RAT} Pick 1-{} [{default}]", opts.len()))
    );
    let _ = io::stderr().flush();
    let n = inp
        .line()
        .and_then(|l| l.trim().parse::<usize>().ok())
        .unwrap_or(default);
    if n < 1 || n > opts.len() {
        default
    } else {
        n
    }
}

/// Picks one option and returns its 1-based position in `opts`. `yes` takes the default without asking.
pub fn pick(
    p: &Paint,
    inp: &mut Input,
    yes: bool,
    q: &Ask,
    can_back: bool,
) -> Result<Answer<usize>, Abort> {
    if yes {
        return Ok(Answer::Value(q.default));
    }
    if inp.tty {
        if let Ok(r) = pick_raw(p, q, can_back) {
            return r;
        }
    }
    Ok(Answer::Value(numbered(p, inp, q.msg, q.default, q.opts)))
}

/// Checkbox list of `(id, label)`. Returns the ticked ids in item order.
pub fn check(
    p: &Paint,
    label: &str,
    items: &[(String, String)],
    checked: &[String],
    can_back: bool,
) -> Result<Answer<Vec<String>>, Abort> {
    let n = items.len();
    let mut on: Vec<String> = checked.to_vec();
    let Ok(_guard) = Raw::on() else {
        return Ok(Answer::Value(checked.to_vec()));
    };
    let mut e = io::stderr();
    let (mut sel, mut up, mut empty) = (0, 0, false);
    let out = loop {
        let rows: Vec<Line> = items
            .iter()
            .enumerate()
            .map(|(i, (id, label))| {
                let cursor = if i == sel { p.blue("❯") } else { " ".into() };
                let tick = if on.contains(id) {
                    p.green("◼")
                } else {
                    p.dim("◻")
                };
                Line {
                    mark: format!("{cursor} {tick}"),
                    name: label.clone(),
                    hint: String::new(),
                }
            })
            .collect();
        let foot = if empty {
            p.red("pick at least one host")
        } else {
            keys(p, "space tick   a all   ", can_back)
        };
        empty = false;
        up = draw(p, &mut e, up, (label, ""), &rows, sel, &foot).map_err(|_| Abort)?;
        match read_key().map_err(|_| Abort)? {
            Key::Up => sel = (sel + n - 1) % n,
            Key::Down => sel = (sel + 1) % n,
            Key::Space => {
                let id = &items[sel].0;
                match on.iter().position(|x| x == id) {
                    Some(at) => {
                        on.remove(at);
                    }
                    None => on.push(id.clone()),
                }
            }
            Key::All => {
                if items.iter().all(|i| on.contains(&i.0)) {
                    on.clear();
                } else {
                    on = items.iter().map(|i| i.0.clone()).collect();
                }
            }
            Key::Back if can_back => break Ok(Answer::Back),
            Key::Enter if !on.is_empty() => {
                break Ok(Answer::Value(
                    items
                        .iter()
                        .filter(|i| on.contains(&i.0))
                        .map(|i| i.0.clone())
                        .collect(),
                ))
            }
            Key::Enter => empty = true,
            Key::Abort => break Err(Abort),
            _ => {}
        }
    };
    erase(&mut e, up).map_err(|_| Abort)?;
    out
}

/// Leaves the answer on screen in `ANSWER_LINES` lines.
pub fn answered(p: &Paint, label: &str, value: &str) {
    let value = p.dim(&ellipsize(value, width() - 4));
    eprintln!("{0}\n{1}  {label}\n{0}  {value}", p.bar(), p.green("◇"));
}

const ANSWER_LINES: usize = 3;

/// Takes the last answer off the screen, to ask it again.
pub fn unanswer() {
    let _ = erase(&mut io::stderr(), ANSWER_LINES);
}
