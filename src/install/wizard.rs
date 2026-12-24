use super::assets::{host, host_ids, HOSTS_TABLE};
use super::pick::{answered, check, pick, unanswer, Abort, Answer, Ask};
use super::Session;
use crate::rail::width;
use crate::tui::text::ellipsize;

const MODELS: [&str; 4] = ["fable", "opus", "sonnet", "haiku"];
const SONNET_INDEX: usize = 3;
const HAIKU_INDEX: usize = 4;

enum Models {
    Back,
    Default,
    Pick(String, String),
}

fn label(step: &str) -> &'static str {
    match step {
        "hosts" => "Hosts",
        "models" => "Sub-agent models",
        "lanes" => "Parallel lanes",
        _ => "Package manager",
    }
}

fn rep(n: usize) -> String {
    "─".repeat(n)
}

fn plain_rows(opts: &[String]) -> Vec<(usize, String, &'static str)> {
    opts.iter()
        .enumerate()
        .map(|(i, o)| (i + 1, o.clone(), ""))
        .collect()
}

fn row(label: &str, value: &str) -> String {
    format!("{label:<16} {value}")
}

impl Session<'_> {
    pub(super) fn host_detected(&self, id: &str) -> bool {
        if id == "claude" && self.claude.is_dir() {
            return true;
        }
        host(id).is_some_and(|h| self.which(h.3).is_some())
    }

    fn detected(&self) -> Vec<&'static str> {
        host_ids()
            .into_iter()
            .filter(|id| self.host_detected(id))
            .collect()
    }

    fn have_tty(&self) -> bool {
        !self.o.yes && self.input.tty
    }

    fn wiz_steps(&self) -> Vec<&'static str> {
        let mut steps = vec![];
        if !self.o.update {
            if self.o.only.is_none() && self.have_tty() {
                let d = self.detected();
                if !(d.is_empty() || d == ["claude"]) {
                    steps.push("hosts");
                }
            }
            if self.is_selected("claude") {
                steps.push("models");
            }
            if self.o.lane_cap.is_none() {
                steps.push("lanes");
            }
            if self.brew.is_some() || self.mise.is_some() {
                steps.push("pkg");
            }
        }
        steps
    }

    fn ask(&mut self, q: &Ask, can_back: bool) -> Result<Answer<usize>, Abort> {
        pick(&self.ui.paint, &mut self.input, self.o.yes, q, can_back)
    }

    fn wiz_models(&mut self, outer_back: bool) -> Result<Models, Abort> {
        let names: Vec<String> = MODELS.iter().map(|m| m.to_string()).collect();
        let (mut st, mut major) = (1, String::new());
        loop {
            match st {
                1 => {
                    let q = Ask {
                        msg: "Choose radin-batch's sub-agent models? radin picks between them per task (defaults: sonnet, haiku for fact-finding and mechanical tasks)",
                        opts: &["yes".to_string(), "no".to_string()],
                        default: 2,
                        label: label("models"),
                        about: "radin picks between them per task",
                        rows: vec![
                            (2, "Defaults".into(), "sonnet, haiku for small tasks"),
                            (1, "Choose them".into(), ""),
                        ],
                    };
                    match self.ask(&q, outer_back)? {
                        Answer::Back => return Ok(Models::Back),
                        Answer::Value(1) => st = 2,
                        Answer::Value(_) => return Ok(Models::Default),
                    }
                }
                2 => {
                    let q = Ask {
                        msg: "strongest model: hard tasks, review, debug and retries (well-scoped tasks run on sonnet when this is above it)",
                        opts: &names,
                        default: SONNET_INDEX,
                        label: "Strongest model",
                        about: "hard tasks, review, debug, retries; well-scoped tasks stay on sonnet",
                        rows: plain_rows(&names),
                    };
                    match self.ask(&q, true)? {
                        Answer::Back => st = 1,
                        Answer::Value(i) => {
                            major = MODELS[i - 1].to_string();
                            st = 3;
                        }
                    }
                }
                _ => {
                    let q = Ask {
                        msg: "cheapest model: fact-finding and mechanical tasks",
                        opts: &names,
                        default: HAIKU_INDEX,
                        label: "Cheapest model",
                        about: "fact-finding and mechanical tasks",
                        rows: plain_rows(&names),
                    };
                    match self.ask(&q, true)? {
                        Answer::Back => st = 2,
                        Answer::Value(i) => {
                            return Ok(Models::Pick(major, MODELS[i - 1].to_string()))
                        }
                    }
                }
            }
        }
    }

    fn wiz_pkg(&mut self, can_back: bool) -> Result<Answer<String>, Abort> {
        let mut opts = vec![];
        if self.brew.is_some() {
            opts.push("brew".to_string());
        }
        if self.mise.is_some() {
            opts.push("mise".to_string());
        }
        opts.push("curl".to_string());
        let q = Ask {
            msg: "install rtk through",
            opts: &opts,
            default: 1,
            label: label("pkg"),
            about: "installs rtk and fff-mcp",
            rows: plain_rows(&opts),
        };
        Ok(match self.ask(&q, can_back)? {
            Answer::Back => Answer::Back,
            Answer::Value(i) => Answer::Value(opts[i - 1].clone()),
        })
    }

    fn host_names(&self) -> String {
        let names = self.selected.iter().filter_map(|id| host(id).map(|h| h.1));
        names.collect::<Vec<_>>().join(", ")
    }

    fn lanes_text(&self) -> String {
        match self.lane_cap {
            1 => "off".to_string(),
            n => format!("{n} at once"),
        }
    }

    fn answer(&self, step: &str) -> String {
        match step {
            "hosts" => self.host_names(),
            "models" => format!("{}, {} for small tasks", self.major, self.minor),
            "lanes" => self.lanes_text(),
            _ => self.pkg.clone(),
        }
    }

    pub(super) fn review_box(&self, title: &str) {
        let ui = &self.ui;
        let p = &ui.paint;
        let mut rows = vec![row("Hosts", &self.host_names())];
        if self.is_selected("claude") {
            rows.push(row(
                "Models",
                &format!("{}: hard tasks, review, debug, retries", self.major),
            ));
            rows.push(row(
                "",
                &format!("{}: fact-finding, mechanical tasks", self.minor),
            ));
        } else {
            rows.push(row("Models", "n/a, Claude Code not selected"));
        }
        rows.push(row("Parallel lanes", &self.lanes_text()));
        rows.push(row("Package manager", &self.pkg));
        let into = self.rh.strip_prefix(&self.home).unwrap_or(&self.rh);
        rows.push(row("Install into", &format!("~/{}", into.display())));
        if ui.rail.is_some() {
            println!("{}\n{}  {title}", p.bar(), p.green("◇"));
            for r in &rows {
                ui.line(&p.dim(&ellipsize(r, width() - 4)));
            }
            return;
        }
        let w = rows
            .iter()
            .map(|r| r.chars().count())
            .chain([title.chars().count()])
            .max()
            .unwrap();
        let tl = title.chars().count();
        println!(
            "{} {} {}",
            p.blue("┌─"),
            ui.bold(title),
            p.blue(&format!("{}┐", rep(w - tl - 1)))
        );
        for r in &rows {
            let pad = " ".repeat(w - r.chars().count());
            println!("{} {r}{pad} {}", p.blue("│"), p.blue("│"));
        }
        println!("{}", p.blue(&format!("└{}┘", rep(w + 2))));
    }

    /// Asks every question before the first write, then prints the Review or Recap when no answer is on screen.
    pub(super) fn wizard(&mut self) -> Result<(), Abort> {
        let asked = self.have_tty() && !self.o.update;
        // All ticked: Enter confirms the ticks, not the highlighted row, so an unticked host is easy to lose.
        let mut checked: Vec<String> = self.detected().into_iter().map(String::from).collect();
        let mut pos = 1usize;
        loop {
            let steps = self.wiz_steps();
            if pos > steps.len() {
                // The rail already shows every answer.
                if !(asked && self.ui.rail.is_some()) {
                    self.review_box(if self.o.update { "Recap" } else { "Review" });
                }
                return Ok(());
            }
            let name = steps[pos - 1];
            let can_back = pos > 1;
            let back = match name {
                "hosts" => self.step_hosts(&mut checked, can_back)?,
                "models" => self.step_models(can_back)?,
                "lanes" => self.step_lanes(can_back)?,
                _ => match self.wiz_pkg(can_back)? {
                    Answer::Back => true,
                    Answer::Value(p) => {
                        self.pkg = p;
                        false
                    }
                },
            };
            if back {
                pos -= 1;
                unanswer();
            } else {
                pos += 1;
                if asked {
                    answered(&self.ui.paint, label(name), &self.answer(name));
                }
            }
        }
    }

    fn step_hosts(&mut self, checked: &mut Vec<String>, can_back: bool) -> Result<bool, Abort> {
        let items: Vec<(String, String)> = self
            .detected()
            .into_iter()
            .map(|id| (id.to_string(), host(id).unwrap().1.to_string()))
            .collect();
        match check(
            &self.ui.paint,
            "Install radin for",
            &items,
            checked,
            can_back,
        )? {
            Answer::Back => Ok(true),
            Answer::Value(ids) => {
                *checked = ids.clone();
                self.selected = HOSTS_TABLE
                    .iter()
                    .map(|h| h.0)
                    .filter(|id| ids.iter().any(|i| i == id))
                    .collect();
                Ok(false)
            }
        }
    }

    /// Off stores a lane cap of 1, which keeps every run in main mode.
    fn step_lanes(&mut self, can_back: bool) -> Result<bool, Abort> {
        let opts: Vec<String> = ["off", "2 lanes", "3 lanes", "4 lanes"]
            .map(String::from)
            .to_vec();
        let q = Ask {
            msg: "Parallel lanes for radin-batch",
            opts: &opts,
            default: 2,
            label: label("lanes"),
            about: "epics that radin-batch works at the same time",
            rows: plain_rows(&opts),
        };
        match self.ask(&q, can_back)? {
            Answer::Back => Ok(true),
            Answer::Value(i) => {
                self.lane_cap = i as u32;
                Ok(false)
            }
        }
    }

    fn step_models(&mut self, can_back: bool) -> Result<bool, Abort> {
        match self.wiz_models(can_back)? {
            Models::Back => return Ok(true),
            Models::Default => {
                self.models_picked = false;
                self.major = "sonnet".into();
                self.minor = "haiku".into();
            }
            Models::Pick(a, b) => {
                self.models_picked = true;
                self.major = a;
                self.minor = b;
            }
        }
        Ok(false)
    }
}
