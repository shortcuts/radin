use super::Session;
use crate::{allow, hook};

impl Session<'_> {
    /// Adds the Read rule for ~/.radin.
    pub(super) fn allow_reads(&self) {
        if !self.is_selected("claude") {
            return;
        }
        let (code, _, _) = allow::allow(self.c);
        if code != 0 {
            self.ui
                .warn("could not add the Read rule for ~/.radin to settings.json --");
            self.ui
                .warn_more("Claude Code will ask before each read of radin's own files.");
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
                .warn_more("Claude Code will not check new code comments at write time.");
        }
    }
}
