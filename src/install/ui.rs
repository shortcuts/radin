use crate::rail::{self, Paint, Rail};
use std::time::Instant;

pub const RAT: &str = "🐀";

/// The installer's output: the rail on a terminal, plain lines in a pipe or with `--verbose`.
pub struct Ui {
    pub paint: Paint,
    pub rail: Option<Rail>,
    pub loud: bool,
    /// The rail that `radin update` opened goes on, so this run prints no header.
    joined: bool,
    step_n: usize,
    step_total: usize,
    step_name: Option<String>,
    step_done: String,
    step_t0: Instant,
    t0: Instant,
}

impl Ui {
    pub fn new(
        loud: bool,
        verbose: bool,
        step_total: usize,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Ui {
        use std::io::IsTerminal;
        let paint = Paint::new(std::io::stdout().is_terminal(), env);
        Ui {
            paint,
            rail: (rail::live(env) && !verbose).then(|| Rail::new(paint)),
            loud: loud || verbose,
            joined: env(rail::OPEN_ENV).is_some(),
            step_n: 0,
            step_total,
            step_name: None,
            step_done: String::new(),
            step_t0: Instant::now(),
            t0: Instant::now(),
        }
    }

    pub fn bold(&self, t: &str) -> String {
        self.paint.bold(t)
    }

    pub fn say(&self, msg: &str) {
        println!("{} {msg}", self.paint.blue(RAT));
    }
    pub fn info(&self, msg: &str) {
        match &self.rail {
            _ if !self.loud => {}
            Some(r) => r.under_wrapped(msg),
            None => self.say(msg),
        }
    }
    pub fn ok(&self, msg: &str) {
        match &self.rail {
            _ if !self.loud => {}
            Some(r) => r.under(&format!("{} {msg}", self.paint.green("✓"))),
            None => println!("{} {msg}", self.paint.green(RAT)),
        }
    }
    pub fn warn(&self, msg: &str) {
        match &self.rail {
            Some(r) => r.warn(msg),
            None => println!("{} {msg}", self.paint.yellow(RAT)),
        }
    }
    /// The next line of the last warning.
    pub fn warn_more(&self, msg: &str) {
        match &self.rail {
            Some(r) => r.under_wrapped(msg),
            None => self.warn(msg),
        }
    }
    /// Text the user copies or a script reads, never wrapped.
    pub fn line(&self, text: &str) {
        match &self.rail {
            Some(r) => text.lines().for_each(|l| r.under(l)),
            None => println!("{text}"),
        }
    }
    /// What a failed command printed.
    pub fn log(&self, text: &str) {
        match &self.rail {
            _ if text.is_empty() => {}
            Some(r) => r.log(text),
            None => eprintln!("{text}"),
        }
    }
    /// A companion that failed to `verb`, with what its installer printed.
    pub fn tool_failed(&self, name: &str, verb: &str, log: &str) {
        let Some(r) = &self.rail else {
            self.log(log);
            self.warn(&format!(
                "{name} {verb} failed -- radin itself is unaffected."
            ));
            return;
        };
        r.done(name, false);
        r.warn(&format!("{name} did not {verb}"));
        r.log(log);
        r.under(&format!("Retry with {}", self.paint.blue("radin update")));
    }
    pub fn err(&self, msg: &str) {
        match &self.rail {
            Some(r) => {
                r.finish("", false);
                r.error(msg);
            }
            None => eprintln!("{}", self.paint.red(&format!("{RAT} {msg}"))),
        }
    }

    pub fn plan(&self, names: Vec<String>) {
        if let Some(r) = &self.rail {
            r.plan(names);
        }
    }
    pub fn start(&self, name: &str) {
        if let Some(r) = &self.rail {
            r.start(name);
        }
    }
    pub fn tail(&self, name: &str, line: &str) {
        if let Some(r) = &self.rail {
            r.tail(name, line);
        }
    }
    pub fn done(&self, name: &str, ok: bool) {
        if let Some(r) = &self.rail {
            r.done(name, ok);
        }
    }

    pub fn finish_step(&mut self) {
        let Some(name) = self.step_name.take() else {
            return;
        };
        if let Some(r) = &self.rail {
            r.finish(&self.step_done, true);
        } else if !self.loud {
            println!(
                "{} {name} {}",
                self.paint.green("✓"),
                self.paint
                    .dim(&format!("({}s)", self.step_t0.elapsed().as_secs()))
            );
        }
    }

    /// Opens a step. The rail shows `done` in its place once it ends.
    pub fn step(&mut self, name: &str, done: &str) {
        self.finish_step();
        self.step_done = done.to_string();
        if let Some(r) = &self.rail {
            self.step_name = Some(name.to_string());
            r.begin(name);
        } else {
            self.open_plain(name);
        }
    }

    /// A step too short for a rail mark of its own: the rail keeps the open one.
    pub fn substep(&mut self, name: &str) {
        if self.rail.is_none() {
            self.finish_step();
            self.open_plain(name);
        }
    }

    fn open_plain(&mut self, name: &str) {
        self.step_n += 1;
        self.step_name = Some(name.to_string());
        self.step_t0 = Instant::now();
        if self.loud {
            let line = format!("{RAT} [{}/{}] {name}", self.step_n, self.step_total);
            println!("\n{}", self.paint.paint("1;35", &line));
        }
    }

    pub fn elapsed(&self) -> std::time::Duration {
        self.t0.elapsed()
    }

    pub fn banner(&self) {
        if self.rail.is_some() {
            if !self.joined {
                println!("{}", self.paint.head("radin"));
            }
            return;
        }
        println!("\n{}", self.paint.paint("1;35", "  🐀 radin install"));
        println!(
            "{}\n",
            self.paint.dim("  Installs radin's skills and companion tools for the hosts you pick.\n  It asks for hosts, sub-agent models and a package manager before the first write.")
        );
    }
}
