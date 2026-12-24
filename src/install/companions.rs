use super::{fff, ui::Ui, Session, Stop};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PSTACK_RAW: &str =
    "https://raw.githubusercontent.com/cursor/plugins/refs/heads/main/pstack/skills";
pub(crate) const PSTACK_SKILLS: [&str; 4] = ["unslop", "technical-writing", "sharpen", "reframe"];
const CAVEMAN_CODEX: &str = "curl -fsSL https://raw.githubusercontent.com/JuliusBrussee/caveman/main/install.sh | bash -s -- --only codex --non-interactive";
const PONYTAIL_CODEX: &str =
    "codex plugin marketplace add DietrichGebert/ponytail && codex plugin add ponytail@ponytail";
const RTK_CODEX: &str = "rtk init -g --codex";
const CAVEMAN_OPENCODE: &str = "curl -fsSL https://raw.githubusercontent.com/JuliusBrussee/caveman/main/install.sh | bash -s -- --only opencode --non-interactive";
const PONYTAIL_OPENCODE: &str = "opencode plugin add @dietrichgebert/ponytail";
const RTK_OPENCODE: &str = "rtk init -g --opencode";
const THERMO_INSTALL: &str = "npx -y skills@latest add \"https://github.com/cursor/plugins/tree/main/cursor-team-kit/skills/thermo-nuclear-code-quality-review\" -g -a claude-code -y";
const THERMO_RAW: &str = "https://raw.githubusercontent.com/cursor/plugins/refs/heads/main/cursor-team-kit/skills/thermo-nuclear-code-quality-review/SKILL.md";

const PLUGINS: [(&str, &str, &str); 3] = [
    ("caveman", "caveman@caveman", "JuliusBrussee/caveman"),
    ("ponytail", "ponytail@ponytail", "DietrichGebert/ponytail"),
    (
        "mattpocock-skills",
        "mattpocock-skills@claude-plugins-official",
        "anthropics/claude-plugins-official",
    ),
];

pub fn which_in(path: &str, name: &str) -> Option<PathBuf> {
    path.split(':')
        .map(|d| Path::new(if d.is_empty() { "." } else { d }).join(name))
        .find(|p| fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// Runs a shell command with stdin closed. Returns whether it succeeded and its combined output.
/// bash with pipefail: a failed `curl` in `curl ... | bash` must fail the install step.
/// `on` gets each line as it arrives.
fn sh(cmd: &str, verbose: bool, on: &dyn Fn(&str)) -> (bool, String) {
    let mut c = Command::new("bash");
    c.args(["-o", "pipefail"]).stdin(Stdio::null());
    if verbose {
        let ok = c.arg("-c").arg(cmd).status().is_ok_and(|s| s.success());
        return (ok, String::new());
    }
    c.arg("-c").arg(format!("exec 2>&1; {cmd}"));
    crate::rail::stream(&mut c, on)
}

fn tail20(log: &str) -> String {
    let lines: Vec<&str> = log.lines().collect();
    lines[lines.len().saturating_sub(20)..].join("\n")
}

/// Runs one installer under its row. Jobs run on threads, so the caller reports the result after joining.
fn install_tool_job(ui: &Ui, name: &str, cmd: &str, verbose: bool) -> (bool, String) {
    ui.start(name);
    let r = sh(cmd, verbose, &|l| ui.tail(name, l));
    ui.done(name, r.0);
    r
}

fn strip_invocation(text: &str) -> String {
    text.split_inclusive('\n')
        .filter(|l| !l.starts_with("disable-model-invocation:"))
        .collect()
}

fn curl_to(url: &str, out: &Path) -> bool {
    Command::new("curl")
        .args(["-fsSL", url, "-o"])
        .arg(out)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn starts_with_frontmatter(p: &Path) -> bool {
    fs::read(p).is_ok_and(|b| b.starts_with(b"---"))
}

impl Session<'_> {
    fn emit(&self, name: &str, (ok, log): (bool, String)) {
        if ok {
            self.ui.ok(&format!("{name} installed."));
        } else {
            self.ui.tool_failed(name, "install", &tail20(&log));
        }
    }

    fn install_tool(&self, name: &str, cmd: &str) {
        self.emit(name, install_tool_job(&self.ui, name, cmd, self.o.verbose));
    }

    fn rtk_cmd(&self, mgr: &str) -> String {
        match (mgr, &self.brew, &self.mise) {
            ("brew", Some(b), _) => format!("{0} install rtk || {0} upgrade rtk", b.display()),
            ("mise", _, Some(m)) => format!("{} use -g aqua:rtk-ai/rtk@latest", m.display()),
            _ => "curl -fsSL https://raw.githubusercontent.com/rtk-ai/rtk/refs/heads/master/install.sh | sh".into(),
        }
    }

    pub(super) fn dry_run_commands(&self) {
        let mgr = match self
            .prev
            .as_ref()
            .map(|m| m.package_manager.clone())
            .filter(|m| !m.is_empty())
        {
            Some(m) => m,
            None if self.brew.is_some() => "brew".into(),
            None if self.mise.is_some() => "mise".into(),
            None => "curl".into(),
        };
        self.ui.line(&format!(
            "run {}\nrun {}",
            self.rtk_cmd(&mgr),
            self.fff_cmd(&mgr)
        ));
        if self.retires_cbm() && self.retired_bin().is_some() {
            self.ui.line(&format!("run {}", Self::cbm_uninstall_cmd()));
        }
        if self.is_selected("claude") {
            self.ui.line(&format!("run {THERMO_INSTALL}"));
            for n in PSTACK_SKILLS {
                self.ui
                    .line(&format!("run curl -fsSL {PSTACK_RAW}/{n}/SKILL.md"));
            }
            for p in PLUGINS {
                self.ui.line(&format!("run claude plugin install {}", p.1));
            }
            let fff = fff::cli_args("claude", true, fff::BIN).join(" ");
            self.ui.line(&format!("run claude {fff}"));
        }
        if self.is_selected("codex") {
            self.ui.line(&format!(
                "write {}",
                self.codex_home.join("AGENTS.md").display()
            ));
            for c in [CAVEMAN_CODEX, PONYTAIL_CODEX, RTK_CODEX] {
                self.ui.line(&format!("run {c}"));
            }
            let fff = fff::cli_args("codex", true, fff::BIN).join(" ");
            self.ui.line(&format!("run codex {fff}"));
        }
        if self.is_selected("opencode") {
            self.ui.line(&format!(
                "write {}",
                self.opencode_dir.join("AGENTS.md").display()
            ));
            self.ui
                .line(&format!("write {}", self.opencode_config.display()));
            for p in self.opencode_paths() {
                self.ui.line(&format!("write {}", p.display()));
            }
            for c in [CAVEMAN_OPENCODE, PONYTAIL_OPENCODE, RTK_OPENCODE] {
                self.ui.line(&format!("run {c}"));
            }
        }
        if self.agents_selected() {
            for (n, base, files) in self.agents_rows() {
                if self.agents_skill_wanted(&n) {
                    for f in files {
                        self.ui.line(&format!("run curl -fsSL {base}/{f}"));
                    }
                }
            }
        }
    }

    pub(super) fn agents_selected(&self) -> bool {
        self.selected
            .iter()
            .any(|id| super::assets::host(id).unwrap().2 == "agents")
    }

    fn agents_rows(&self) -> Vec<(String, String, Vec<String>)> {
        let text = self.assets.lib("companion-skills.txt").unwrap_or_default();
        String::from_utf8_lossy(&text)
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| {
                let f: Vec<&str> = l.split_whitespace().collect();
                (f.len() >= 4).then(|| {
                    (
                        f[0].to_string(),
                        f[2].to_string(),
                        f[3].split(',').map(String::from).collect(),
                    )
                })
            })
            .collect()
    }

    fn agents_skill_present(&self, name: &str) -> bool {
        self.home
            .join(format!(".agents/skills/{name}/SKILL.md"))
            .is_file()
            || (self.is_selected("opencode")
                && self
                    .opencode_dir
                    .join(format!("skills/{name}/SKILL.md"))
                    .is_file())
    }

    fn agents_skill_wanted(&self, name: &str) -> bool {
        if self
            .prev
            .as_ref()
            .is_some_and(|m| m.agents_skills.iter().any(|n| n == name))
        {
            return true;
        }
        !self.agents_skill_present(name)
            && !self.home.join(format!(".agents/skills/{name}")).is_dir()
    }

    pub(super) fn plugin_state(&mut self, id: &str) -> Option<&'static str> {
        if self.plugin_list.is_none() {
            let out = Command::new("claude")
                .args(["plugin", "list"])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok();
            self.plugin_list = Some(
                out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                    .unwrap_or_default(),
            );
        }
        let (mut cur, mut scope, mut state) = (false, "", None);
        for l in self.plugin_list.as_deref().unwrap_or("").lines() {
            let f: Vec<&str> = l.split_whitespace().collect();
            if l.contains("❯ ") {
                cur = f.get(1) == Some(&id);
                scope = "";
            } else if cur && l.contains("Scope:") {
                scope = f.get(1).copied().unwrap_or("");
            } else if cur && scope == "user" && l.contains("Status:") {
                state = Some(if l.contains("disabled") {
                    "disabled"
                } else {
                    "enabled"
                });
            }
        }
        state
    }

    fn install_plugin(&mut self, name: &str, id: &str, source: &str) {
        self.ui.start(name);
        if self.which("claude").is_none() {
            self.ui.warn(&format!(
                "{name} skipped: the 'claude' CLI is not on PATH. Install Claude Code, then re-run install.sh."
            ));
            self.ui.done(name, false);
            return;
        }
        let state = self.plugin_state(id);
        let (cmds, done, fail) = if state.is_some() {
            (
                vec![
                    "claude plugin marketplace update".to_string(),
                    format!("claude plugin update {id}"),
                ],
                "updated",
                "update",
            )
        } else {
            (
                vec![
                    format!("claude plugin marketplace add {source}"),
                    format!("claude plugin install {id}"),
                ],
                "installed",
                "install",
            )
        };
        let (ok, log) = install_tool_job(&self.ui, name, &cmds.join("; "), self.o.verbose);
        if ok {
            self.ui.ok(&format!("{name} {done}."));
        } else {
            self.ui.tool_failed(name, fail, &tail20(&log));
        }
        self.plugin_list = None;

        if self.plugin_state(id) != Some("disabled") {
            return;
        }
        let _ = Command::new("claude")
            .args(["plugin", "enable", "--scope", "user", id])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        self.plugin_list = None;
        if self.plugin_state(id) != Some("enabled") {
            self.ui.warn(&format!(
                "{name} is installed but disabled, so its hooks do not run. Run: claude plugin enable --scope user {id}"
            ));
        }
    }

    fn thermo(&self) -> Result<(), Stop> {
        const NAME: &str = "thermo-nuclear";
        self.ui.start(NAME);
        let skills = self.claude.join("skills");
        let skill = skills.join("thermo-nuclear/SKILL.md");
        if self.which("npx").is_some() {
            let (ok, log) = sh(THERMO_INSTALL, false, &|l| self.ui.tail(NAME, l));
            if !ok {
                self.ui.log(log.trim_end());
                return Err(Stop::Fail(1));
            }
            let src = skills.join("thermo-nuclear-code-quality-review");
            if src.is_dir() {
                let _ = fs::remove_dir_all(skills.join("thermo-nuclear"));
                fs::rename(src, skills.join("thermo-nuclear"))?;
            }
        } else {
            self.ui.warn(
                "npx not found -- falling back to a direct SKILL.md download for thermo-nuclear.",
            );
            fs::create_dir_all(skill.parent().unwrap())?;
            if !curl_to(THERMO_RAW, &skill) {
                return Err(Stop::Fail(1));
            }
        }
        self.ui.done(NAME, true);
        self.ui.ok("thermo-nuclear installed.");

        if let Ok(t) = fs::read_to_string(&skill) {
            fs::write(&skill, strip_invocation(&t))?;
        }
        Ok(())
    }

    fn install_pstack_skill(&mut self, name: &str, tmp: &Path) {
        let dir = self.claude.join("skills").join(name);
        let mine = self.owned_flag(name);
        let file = tmp.join(name);
        if dir.is_dir() && !mine {
            self.ui.done(name, false);
            self.ui.warn(&format!(
                "{name} skipped: {} exists and radin did not install it.",
                dir.display()
            ));
            let _ = fs::remove_file(&file);
            return;
        }
        if starts_with_frontmatter(&file) {
            let body = strip_invocation(&fs::read_to_string(&file).unwrap_or_default());
            if fs::create_dir_all(&dir)
                .and_then(|_| fs::write(dir.join("SKILL.md"), body))
                .is_ok()
            {
                self.ui.done(name, true);
                self.ui.ok(&format!("{name} installed."));
                self.pstack_owned.push(name.into());
            }
        } else {
            self.ui.tool_failed(name, "download", "");
            if mine && dir.join("SKILL.md").is_file() {
                self.pstack_owned.push(name.into());
            }
        }
        let _ = fs::remove_file(&file);
    }

    pub(super) fn owned_flag(&self, tool: &str) -> bool {
        self.prev
            .as_ref()
            .and_then(|m| m.companion_tools.get(tool))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    /// The pstack fetches and the rtk and fff-mcp installs touch disjoint paths and wait on the network, so they run at once.
    fn rtk_fff_and_pstack(&mut self) -> Result<(), Stop> {
        let claude = self.is_selected("claude");
        let tmp = std::env::temp_dir().join(format!("radin-pstack-{}", std::process::id()));
        fs::create_dir_all(&tmp)?;
        let ui = &self.ui;
        let rtk = self.rtk_cmd(&self.pkg);
        let fff = self.fff_cmd(&self.pkg);
        let verbose = self.o.verbose;
        let (mut rtk_r, mut fff_r) = Default::default();
        std::thread::scope(|sc| {
            if claude {
                for n in PSTACK_SKILLS {
                    let out = tmp.join(n);
                    sc.spawn(move || {
                        ui.start(n);
                        ui.done(n, curl_to(&format!("{PSTACK_RAW}/{n}/SKILL.md"), &out));
                    });
                }
            }
            if !verbose {
                let a = sc.spawn(|| install_tool_job(ui, "rtk", &rtk, false));
                let f = sc.spawn(|| install_tool_job(ui, fff::BIN, &fff, false));
                rtk_r = a.join().unwrap_or_default();
                fff_r = f.join().unwrap_or_default();
            }
        });
        if claude {
            for n in PSTACK_SKILLS {
                self.install_pstack_skill(n, &tmp);
            }
        } else {
            for n in PSTACK_SKILLS {
                if self.owned_flag(n) {
                    self.pstack_owned.push(n.into());
                }
            }
        }
        if verbose {
            self.install_tool("rtk", &rtk);
            self.install_tool(fff::BIN, &fff);
        } else {
            self.emit("rtk", rtk_r);
            self.emit(fff::BIN, fff_r);
        }
        let _ = fs::remove_dir(&tmp);
        Ok(())
    }

    fn agent_hosts(&self, host: &str, steps: [(&str, &str); 3]) {
        let cli = super::assets::host(host).unwrap().3;
        if self.which(cli).is_none() {
            return;
        }
        let tag = |t: &str| format!("{t}-{host}");
        self.install_tool(&tag("caveman"), steps[0].1);
        self.install_tool(&tag("ponytail"), steps[1].1);
        if self.which("rtk").is_some() {
            self.install_tool(&tag("rtk"), steps[2].1);
        } else {
            self.ui.warn(&format!(
                "rtk not found: skipping rtk init for {}.",
                if host == "codex" { "Codex" } else { host }
            ));
        }
    }

    fn backup_copy(&self, src: &Path, name: &str, what: &str) -> Result<(), Stop> {
        if !src.is_file() {
            return Ok(());
        }
        let dst = self.rh.join(format!("backups/{name}.{}.bak", self.stamp));
        fs::create_dir_all(dst.parent().unwrap())?;
        if dst.exists() {
            return Ok(());
        }
        fs::copy(src, &dst)?;
        self.ui.info(&format!(
            "{what} copied to {}: restore it by hand if a companion replaces your {}.",
            dst.display(),
            if name == "hooks.json" {
                "hooks"
            } else {
                "settings"
            }
        ));
        Ok(())
    }

    fn resolve_agents_skill(
        &mut self,
        name: &str,
        base: &str,
        files: &[String],
    ) -> Result<(), Stop> {
        let dir = self.home.join(".agents/skills").join(name);
        let mine = self
            .prev
            .as_ref()
            .is_some_and(|m| m.agents_skills.iter().any(|n| n == name));
        if !self.agents_skill_wanted(name) {
            if dir.is_dir() && !self.agents_skill_present(name) {
                self.ui.warn(&format!(
                    "{name} skipped: {} exists and radin did not install it.",
                    dir.display()
                ));
            }
            if mine {
                self.agents_owned.push(name.into());
            }
            return Ok(());
        }
        self.ui.start(name);
        let tmp = std::env::temp_dir().join(format!("radin-agents-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mut good = true;
        for f in files {
            let out = tmp.join(f);
            fs::create_dir_all(out.parent().unwrap())?;
            good &= curl_to(&format!("{base}/{f}"), &out)
                && fs::metadata(&out).is_ok_and(|m| m.len() > 0);
        }
        good &= starts_with_frontmatter(&tmp.join("SKILL.md"));
        if good {
            let text =
                strip_invocation(&fs::read_to_string(tmp.join("SKILL.md")).unwrap_or_default());
            let mut done = false;
            let body: String = text
                .split_inclusive('\n')
                .map(|l| {
                    if !done && l.starts_with("name:") {
                        done = true;
                        format!("name: {name}\n")
                    } else {
                        l.to_string()
                    }
                })
                .collect();
            fs::write(tmp.join("SKILL.md"), body)?;
            for f in files {
                let dst = dir.join(f);
                fs::create_dir_all(dst.parent().unwrap())?;
                fs::copy(tmp.join(f), dst)?;
            }
            self.ui.done(name, true);
            self.ui.ok(&format!(
                "{name} installed to {}.",
                self.ui.bold(&dir.display().to_string())
            ));
            self.agents_owned.push(name.into());
        } else {
            self.ui.tool_failed(name, "download", "");
            if mine && dir.join("SKILL.md").is_file() {
                self.agents_owned.push(name.into());
            }
        }
        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }

    /// The rail's row for every companion this run touches, in the order they start.
    fn companion_names(&self) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        let claude = self.is_selected("claude");
        if claude {
            v.push("thermo-nuclear".into());
            v.extend(PSTACK_SKILLS.map(String::from));
        }
        v.extend(["rtk".into(), fff::BIN.into()]);
        if claude {
            v.extend(PLUGINS.map(|p| p.0.to_string()));
        }
        for host in ["codex", "opencode"] {
            if self.is_selected(host) && self.which(host).is_some() {
                v.extend(["caveman", "ponytail", "rtk"].map(|t| format!("{t}-{host}")));
            }
        }
        if self.agents_selected() {
            let rows = self.agents_rows().into_iter().map(|r| r.0);
            v.extend(rows.filter(|n| self.agents_skill_wanted(n)));
        }
        v.extend(self.selected.iter().map(|h| format!("fff for {h}")));
        v
    }

    pub(super) fn companions_step(&mut self) -> Result<(), Stop> {
        self.ui.plan(self.companion_names());
        if self.is_selected("claude") {
            self.thermo()?;
        }
        self.rtk_fff_and_pstack()?;
        if self.is_selected("claude") {
            for (name, id, src) in PLUGINS {
                self.install_plugin(name, id, src);
                if name == "ponytail" {
                    let band = self.claude.join(".ponytail-band");
                    if !band.exists() {
                        fs::create_dir_all(&self.claude)?;
                        fs::write(band, "off")?;
                    }
                }
            }
        }
        if self.is_selected("codex") && self.which("codex").is_some() {
            self.backup_copy(
                &self.codex_home.join("hooks.json"),
                "hooks.json",
                "hooks.json",
            )?;
            self.agent_hosts(
                "codex",
                [
                    ("caveman", CAVEMAN_CODEX),
                    ("ponytail", PONYTAIL_CODEX),
                    ("rtk", RTK_CODEX),
                ],
            );
        }
        if self.is_selected("opencode") {
            self.backup_copy(
                &self.opencode_config.clone(),
                "opencode.json",
                "opencode config",
            )?;
            self.agent_hosts(
                "opencode",
                [
                    ("caveman", CAVEMAN_OPENCODE),
                    ("ponytail", PONYTAIL_OPENCODE),
                    ("rtk", RTK_OPENCODE),
                ],
            );
            self.opencode_allow_rule()?;
        }
        if self.agents_selected() {
            for (n, base, files) in self.agents_rows() {
                self.resolve_agents_skill(&n, &base, &files)?;
            }
        } else if let Some(m) = &self.prev {
            self.agents_owned = m.agents_skills.clone();
        }
        if self.is_selected("codex") && self.which("codex").is_some() {
            self.ui.info("Codex: open /hooks and trust the new hooks once (caveman, ponytail, rtk). radin cannot do this for you.");
        }
        for host in ["claude", "codex", "opencode"] {
            if self.is_selected(host) {
                let row = format!("fff for {host}");
                self.ui.start(&row);
                let ok = self.wire_fff(host);
                self.ui.done(&row, ok);
            } else if self.owned_flag(&format!("fff:{host}")) {
                self.fff_owned.push(format!("fff:{host}"));
            }
        }
        self.retire_cbm()?;
        self.allow_reads();
        self.wire_comment_hook();
        Ok(())
    }
}
