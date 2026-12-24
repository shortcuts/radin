//! Removes codebase-memory-mcp, which older radin versions installed and configured.
use super::Session;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NAME: &str = "codebase-memory-mcp";
const MARKER: &str = "<!-- codebase-memory-mcp MCP tools -->";
const SKILL: &str = "codebase-memory";

/// `text` without the section an older radin appended: from its marker to the next heading, comment or import.
fn without_section(text: &str) -> Option<String> {
    let start = text.find(MARKER)?;
    let mut seen_heading = false;
    let mut end = start;
    for l in text[start..].split_inclusive('\n') {
        let own = l.starts_with(MARKER) || (l.starts_with('#') && !seen_heading);
        if !own && ["#", "<!--", "@"].iter().any(|p| l.starts_with(p)) {
            break;
        }
        seen_heading |= l.starts_with('#');
        end += l.len();
    }
    let (head, tail) = (text[..start].trim_end(), &text[end..]);
    Some(match (head.is_empty(), tail.is_empty()) {
        (true, _) => tail.to_string(),
        (_, true) => format!("{head}\n"),
        _ => format!("{head}\n\n{tail}"),
    })
}

/// True when `file` names the server and its binary is gone, so every session fails to start it.
fn dead_entry(file: &Path) -> bool {
    fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| {
            v["mcpServers"][NAME]["command"]
                .as_str()
                .map(|c| c.starts_with('/') && !Path::new(c).exists())
        })
        .unwrap_or(false)
}

impl Session<'_> {
    fn retired_stamp(&self) -> PathBuf {
        self.rh.join("cbm-wired.stamp")
    }

    pub(super) fn retired_bin(&self) -> Option<PathBuf> {
        let local = self.home.join(".local/bin").join(NAME);
        self.which(NAME)
            .or_else(|| local.is_file().then_some(local))
    }

    /// The skill copies upstream wrote and its uninstall leaves behind.
    fn left_skills(&self) -> Vec<PathBuf> {
        [
            self.home.join(".claude"),
            self.home.join(".agents"),
            self.codex_home.clone(),
            self.opencode_dir.clone(),
        ]
        .into_iter()
        .map(|root| root.join("skills").join(SKILL))
        .filter(|dir| {
            fs::read_to_string(dir.join("SKILL.md"))
                .is_ok_and(|t| t.lines().any(|l| l == format!("name: {SKILL}")))
        })
        .collect()
    }

    /// radin's own record, or a skill whose tool is gone. A present binary without a record is the user's own install.
    pub(super) fn retires_cbm(&self) -> bool {
        self.owned_flag(NAME)
            || self.retired_stamp().is_file()
            || (self.retired_bin().is_none() && !self.left_skills().is_empty())
    }

    pub(super) fn cbm_uninstall_cmd() -> String {
        format!("{NAME} uninstall -y")
    }

    /// Runs upstream's own uninstall, then removes what it leaves. A failure keeps the stamp, so the next install tries again.
    pub(super) fn retire_cbm(&mut self) -> Result<(), super::Stop> {
        if !self.retires_cbm() {
            return Ok(());
        }
        if let Some(bin) = self.retired_bin() {
            let done = Command::new(&bin)
                .args(["uninstall", "-y"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if !done {
                let _ = fs::write(self.retired_stamp(), "");
                self.ui.warn(&format!(
                    "could not remove {NAME}, which radin no longer uses. The next update tries again, or run: {}",
                    Self::cbm_uninstall_cmd()
                ));
                return Ok(());
            }
        }
        let mut left = self.remove_dead_entries();
        for dir in self.left_skills() {
            self.backup_path(&dir)?;
        }
        left |= !self.drop_section();
        if left {
            let _ = fs::write(self.retired_stamp(), "");
            return Ok(());
        }
        let _ = fs::remove_file(self.retired_stamp());
        let _ = fs::remove_file(self.rh.join("cbm-config.log"));
        self.ui.ok(&format!(
            "{NAME} removed: radin no longer uses it. Restart open sessions."
        ));
        let cache = self.home.join(".cache").join(NAME);
        if cache.is_dir() {
            self.ui.info(&format!(
                "Its indexes stay, because they can hold your own notes. Delete them with: rm -r {}",
                cache.display()
            ));
        }
        Ok(())
    }

    /// Upstream edits `~/.claude.json` only. Each `~/.claude*` config directory has its own copy of the entry. Returns whether one is left.
    fn remove_dead_entries(&self) -> bool {
        let mut dirs: Vec<PathBuf> = fs::read_dir(&self.home)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".claude"))
            .map(|e| e.path())
            .chain(
                (self.c.env)("CLAUDE_CONFIG_DIR")
                    .filter(|d| !d.is_empty())
                    .map(PathBuf::from),
            )
            .filter(|d| d.is_dir())
            .collect();
        dirs.push(self.home.clone());
        dirs.sort();
        dirs.dedup();
        let mut left = false;
        for d in dirs {
            let file = d.join(".claude.json");
            if !dead_entry(&file) {
                continue;
            }
            let mut cmd = Command::new("claude");
            cmd.args(["mcp", "remove", "-s", "user", NAME]);
            if d == self.home {
                cmd.env_remove("CLAUDE_CONFIG_DIR");
            } else {
                cmd.env("CLAUDE_CONFIG_DIR", &d);
            }
            let _ = cmd
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if dead_entry(&file) {
                left = true;
                self.ui.warn(&format!(
                    "could not remove the {NAME} server from {} -- remove it with: claude mcp remove -s user {NAME}",
                    file.display()
                ));
            }
        }
        left
    }

    /// Keeps a copy of CLAUDE.md, then cuts the section. Returns whether the file is free of it.
    fn drop_section(&self) -> bool {
        let file = self.home.join(".claude/CLAUDE.md");
        let Ok(text) = fs::read_to_string(&file) else {
            return true;
        };
        let Some(rest) = without_section(&text) else {
            return true;
        };
        let copy = self
            .rh
            .join(format!("backups/CLAUDE.md.{}.bak", self.stamp));
        let saved = copy.parent().is_some_and(|d| fs::create_dir_all(d).is_ok())
            && fs::write(&copy, &text).is_ok();
        if saved && fs::write(&file, rest).is_ok() {
            self.ui.info(&format!(
                "removed the {NAME} section from {}, copy in {}",
                file.display(),
                copy.display()
            ));
            return true;
        }
        self.ui.warn(&format!(
            "could not remove the {NAME} section from {} -- delete it by hand",
            file.display()
        ));
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_section_goes_and_the_text_around_it_stays() {
        let sec = format!("{MARKER}\n## MCP Tools: {NAME}\n\nText.\n\n- a list\n\n");
        let cut = |s: String| without_section(&s).unwrap();
        assert_eq!(
            cut(format!("# Mine\n\n{sec}@RTK.md\n")),
            "# Mine\n\n@RTK.md\n"
        );
        assert_eq!(cut(format!("a\n\n{sec}## Next\nb\n")), "a\n\n## Next\nb\n");
        assert_eq!(cut(format!("a\n{sec}")), "a\n");
        assert_eq!(cut(sec), "");
        assert_eq!(
            without_section(&format!("## MCP Tools: {NAME}\nmine\n")),
            None
        );
    }
}
