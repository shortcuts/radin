use super::Session;
use crate::{allow, hook};
use std::fs;

impl Session<'_> {
    /// Adds the Read rule for ~/.radin, and says once what an older radin wired and no longer uses.
    pub(super) fn allow_reads(&self) {
        let stamp = self.rh.join("cbm-wired.stamp");
        if stamp.is_file() {
            self.ui.info("radin no longer uses codebase-memory-mcp. Its hooks and MCP entry stay until you run: codebase-memory-mcp uninstall");
            let _ = fs::remove_file(stamp);
            let _ = fs::remove_file(self.rh.join("cbm-config.log"));
        }
        if !self.is_selected("claude") {
            return;
        }
        let (code, _, _) = allow::allow(self.c);
        if code != 0 {
            self.ui
                .warn("could not add the Read rule for ~/.radin to settings.json --");
            self.ui
                .warn("Claude Code will ask before each read of radin's own files.");
        } else if self.migrated || self.legacy_left {
            let (code, _, _) = allow::unallow_legacy(self.c);
            if code != 0 {
                self.ui.warn(
                    "could not remove the old Read rule for ~/.claude/.radin from settings.json.",
                );
            }
        }
    }

    pub(super) fn wire_comment_hook(&self) {
        if self.is_selected("claude") && hook::wire(self.c, true).0 != 0 {
            self.ui
                .warn("could not add radin's comment hook to settings.json --");
            self.ui
                .warn("Claude Code will not check new code comments at write time.");
        }
    }
}
