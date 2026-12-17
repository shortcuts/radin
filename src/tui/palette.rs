use ratatui::style::{Color, Modifier, Style};

/// Every style the frame paints, picked once at startup: 256 colours where `TERM` or `COLORTERM` says so, else the 16 every terminal has.
#[derive(Clone)]
pub struct Palette {
    pub color: bool,
    pub sel: Style,
    pub bar: Style,
    pub key: Style,
    pub title: Style,
    pub border: Style,
    pub dim: Style,
    pub epic: Style,
    /// A task's title at the top of the pane.
    pub strong: Style,
    /// Overlay surface: a shade off the frame, so a popup reads as a layer.
    pub pop: Style,
    /// Status glyph and age heat: running, warn, bad.
    pub ok: Style,
    pub warn: Style,
    pub bad: Style,
    /// 21/13, 8/5, 3/2/1.
    pub prio: [Style; 3],
    /// feat, fix, chore, refactor, then an unknown category.
    pub cat: [Style; 5],
}

fn fg(i: u8) -> Style {
    Style::new().fg(Color::Indexed(i))
}

impl Palette {
    pub fn from_env(env: &dyn Fn(&str) -> Option<String>) -> Palette {
        let set = |k: &str| env(k).filter(|v| !v.is_empty());
        if set("NO_COLOR").is_some() {
            Palette::none()
        } else if set("COLORTERM").is_some_and(|c| c == "truecolor" || c == "24bit") {
            Palette::github_dark()
        } else if set("TERM").is_some_and(|t| t.contains("256")) || set("COLORTERM").is_some() {
            Palette::p256()
        } else {
            Palette::p16()
        }
    }

    /// GitHub's `dark_default` Primer colours, for a terminal that takes 24-bit colour.
    pub fn github_dark() -> Palette {
        let rgb = |r: u8, g: u8, b: u8| Color::Rgb(r, g, b);
        let f = |r, g, b| Style::new().fg(rgb(r, g, b));
        let muted = f(0x7d, 0x85, 0x90);
        let blue = f(0x58, 0xa6, 0xff);
        let red = f(0xf8, 0x51, 0x49);
        let yellow = f(0xd2, 0x99, 0x22);
        let green = f(0x3f, 0xb9, 0x50);
        Palette {
            color: true,
            sel: f(0xe6, 0xed, 0xf3).bg(rgb(0x1c, 0x2b, 0x44)).bold(),
            bar: f(0x7d, 0x85, 0x90).bg(rgb(0x16, 0x1b, 0x22)),
            key: yellow.bold(),
            title: blue.bold(),
            border: f(0x30, 0x36, 0x3d),
            dim: muted,
            epic: f(0x79, 0xc0, 0xff).bold(),
            strong: f(0xe6, 0xed, 0xf3).bold(),
            pop: Style::new().bg(rgb(0x16, 0x1b, 0x22)),
            ok: green,
            warn: yellow,
            bad: red,
            prio: [red, yellow, green],
            cat: [
                blue,
                f(0xf7, 0x78, 0xba),
                muted,
                f(0xbc, 0x8c, 0xff),
                Style::new(),
            ],
        }
    }

    pub fn p256() -> Palette {
        Palette {
            color: true,
            sel: fg(231).bg(Color::Indexed(237)).bold(),
            bar: fg(252).bg(Color::Indexed(236)),
            key: fg(214).bold(),
            title: fg(117).bold(),
            border: fg(240),
            dim: fg(244),
            epic: fg(117).bold(),
            strong: fg(231).bold(),
            pop: Style::new().bg(Color::Indexed(235)),
            ok: fg(114),
            warn: fg(221),
            bad: fg(203),
            prio: [fg(203), fg(221), fg(114)],
            cat: [fg(75), fg(211), fg(246), fg(141), Style::new()],
        }
    }

    pub fn p16() -> Palette {
        let c = |c: Color| Style::new().fg(c);
        Palette {
            color: true,
            sel: c(Color::White).bg(Color::Blue).bold(),
            bar: c(Color::White).bg(Color::DarkGray),
            key: c(Color::LightYellow).bold(),
            title: c(Color::LightCyan).bold(),
            border: c(Color::DarkGray),
            dim: Style::new().add_modifier(Modifier::DIM),
            epic: c(Color::Cyan).bold(),
            strong: c(Color::White).bold(),
            pop: Style::new(),
            ok: c(Color::Green),
            warn: c(Color::Yellow),
            bad: c(Color::Red),
            prio: [c(Color::Red), c(Color::Yellow), c(Color::Green)],
            cat: [
                c(Color::Blue),
                c(Color::Magenta),
                c(Color::DarkGray),
                c(Color::LightBlue),
                Style::new(),
            ],
        }
    }

    /// Keeps bold, dim and reverse video so selection, bars and epic headers still read.
    pub fn none() -> Palette {
        let m = |m: Modifier| Style::new().add_modifier(m);
        Palette {
            color: false,
            sel: m(Modifier::BOLD | Modifier::REVERSED),
            bar: m(Modifier::REVERSED),
            key: m(Modifier::BOLD),
            title: m(Modifier::BOLD),
            border: Style::new(),
            dim: m(Modifier::DIM),
            epic: m(Modifier::BOLD),
            strong: m(Modifier::BOLD),
            pop: Style::new(),
            ok: Style::new(),
            warn: Style::new(),
            bad: Style::new(),
            prio: [Style::new(); 3],
            cat: [Style::new(); 5],
        }
    }

    /// A fixed map over the Fibonacci scale, so an unrelated task's number cannot move this one's colour.
    pub fn prio_style(&self, prio: &str) -> Style {
        Self::prio_band(prio).map_or(Style::new(), |b| self.prio[b])
    }

    /// Index into `prio`: 0 for 13 and 21, 1 for 5 and 8, 2 for 1 to 3.
    pub fn prio_band(prio: &str) -> Option<usize> {
        match prio {
            "13" | "21" => Some(0),
            "5" | "8" => Some(1),
            "1" | "2" | "3" => Some(2),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn no_color_drops_every_priority_colour() {
        let p = Palette::from_env(&env(&[("NO_COLOR", "1"), ("TERM", "xterm-256color")]));
        for n in ["1", "5", "13", "21", "7"] {
            assert_eq!(p.prio_style(n), Style::new(), "{n}");
        }
        assert!(!p.color);
    }

    #[test]
    fn empty_no_color_is_ignored() {
        assert!(Palette::from_env(&env(&[("NO_COLOR", "")])).color);
    }

    #[test]
    fn term_256_or_colorterm_picks_the_256_palette() {
        assert_eq!(
            Palette::from_env(&env(&[("TERM", "xterm-256color")])).border,
            fg(240)
        );
        assert_eq!(
            Palette::from_env(&env(&[("COLORTERM", "yes")])).border,
            fg(240)
        );
        let gh = Palette::github_dark().border;
        let tc = env(&[("COLORTERM", "truecolor"), ("TERM", "xterm-256color")]);
        assert_eq!(Palette::from_env(&tc).border, gh);
        assert_eq!(
            Palette::from_env(&env(&[("COLORTERM", "24bit")])).border,
            gh
        );
        assert_eq!(
            Palette::from_env(&env(&[("TERM", "xterm")])).border,
            Palette::p16().border
        );
    }

    #[test]
    fn priority_map_is_absolute() {
        let p = Palette::p256();
        assert_eq!(p.prio_style("21"), p.prio_style("13"));
        assert_eq!(p.prio_style("8"), p.prio[1]);
        assert_eq!(p.prio_style("2"), p.prio[2]);
        assert_eq!(p.prio_style("4"), Style::new());
        assert_eq!(p.prio_style(""), Style::new());
    }
}
