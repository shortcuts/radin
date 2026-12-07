# Host sign-off

The manual layer of host verification. A host counts as stable when every step passes on its real CLI. Run the steps in order in a scratch repo and fill the Result of each step you run. A step with an empty Result is unverified.

## Codex CLI

Tested on codex-cli 0.166.0 (npm `@openai/codex@0.166.0`), macOS 24.6.0 (arm64), 2026-11-06.
Steps 1 to 3, 10 and 11 ran in a temporary `HOME`, `XDG_CONFIG_HOME` and `CODEX_HOME`, with no model call.
The companion fetchers (`curl`, `brew`, `mise`, `npm`) were stubs, so no companion skill downloaded.

| # | Step | Result | Status |
| --- | --- | --- | --- |
| 1 | `./install.sh --yes --only codex` exits 0 and the manifest lists `codex`. | exit 0, manifest lists `codex` | measured |
| 2 | `radin doctor` finds the Codex CLI and prints no radin file as `MISSING`. | `codex found`; the only `MISSING` lines are companion skills (see Deviations) | measured |
| 3 | `make verify-hosts VERIFY_ONLY=codex` prints `OK codex`. | `codex debug prompt-input` lists every shipped skill and the `radin:begin` block; doctor prints `OK       Codex lists radin skills` | measured |
| 4 | Record two entries with `/radin-record`. `radin --host agents backlog show` lists both. | | unverified (needs a model) |
| 5 | Plan one entry with `/radin-plan`. | | unverified (needs a model) |
| 6 | Run `/radin-batch` on both entries. | | unverified (needs a model) |
| 7 | `git log` shows one commit per task and `git status` is clean. | | unverified (needs a model) |
| 8 | `radin --host agents` opens the TUI and `q` quits it. | | unverified (needs a TTY) |
| 9 | A leaf that hits a decision returns `STATUS: BLOCKED (DECISION)`, and the router asks through the question tool, or in Default mode one numbered plain-text question. | | unverified (needs a model) |
| 10 | `./install.sh --yes --update` exits 0 and changes no radin file. | exit 0; the file set differs only by Codex's own plugin cache and lock files | measured |
| 11 | `radin uninstall` exits 0 and leaves no radin file outside `~/.radin/backups`. | exit 0; `~/.radin` is gone, `$CODEX_HOME/AGENTS.md` is empty, no radin file remains under `~/.agents` | measured |

### Codex deviations

- Doctor ends with `15 check(s) failed`. Each one is a `MISSING` companion skill under `~/.agents/skills`, because the fetchers were stubs. No radin file failed.
- `thermo-nuclear download failed` prints on each install and update for the same reason. radin's own files are unaffected.
- Doctor prints `NOTE     no Codex hooks found`, because the stubbed companion step wrote no `hooks.json`. Step 3 never judges it, and trusting hooks in `/hooks` needs a real session.
- Codex's own `~/.codex/skills/.system` files stay after uninstall. They are Codex's, not radin's.

## opencode

Tested on opencode v2.2.5 (mise), macOS 24.6.0 (arm64), 2026-11-06.
Steps 1 to 3, 10 and 11 ran in a temporary `HOME`, `XDG_CONFIG_HOME` and `CODEX_HOME`, with no model call.
The companion fetchers (`curl`, `brew`, `mise`, `npm`) were stubs, so no companion skill downloaded.

| # | Step | Result | Status |
| --- | --- | --- | --- |
| 1 | `./install.sh --yes --only opencode` exits 0 and the manifest lists `opencode`. | exit 0, manifest lists `opencode` | measured |
| 2 | `radin doctor` finds the opencode CLI and prints no radin file as `MISSING`. | `opencode found`; the only `MISSING` lines are companion skills (see Deviations) | measured |
| 3 | `make verify-hosts VERIFY_ONLY=opencode` prints `OK opencode`. | `opencode debug agents --standalone` lists one `radin-<kind>` agent per entry of `KINDS` in `src/install/opencode.rs`; `opencode debug config --standalone` holds the `~/.radin/**` rule | measured |
| 4 | Record two entries with `/radin-record`. `radin --host agents backlog show` lists both. | | unverified (needs a model) |
| 5 | Plan one entry with `/radin-plan`. | | unverified (needs a model) |
| 6 | Run `/radin-batch` on both entries. | | unverified (needs a model) |
| 7 | `git log` shows one commit per task and `git status` is clean. | | unverified (needs a model) |
| 8 | `radin --host agents` opens the TUI and `q` quits it. | | unverified (needs a TTY) |
| 9 | A leaf that hits a decision returns `STATUS: BLOCKED (DECISION)`, and the router asks through the question tool. | | unverified (needs a model) |
| 10 | `./install.sh --yes --update` exits 0 and changes no radin file. | exit 0; the only new file is `~/.radin/backups/opencode.json.<stamp>.bak` | measured |
| 11 | `radin uninstall` exits 0 and leaves no radin file outside `~/.radin/backups`. | exit 0; `~/.radin` and every radin agent file are gone, and `opencode.json` holds no radin rule | measured |

### opencode deviations

- Doctor ends with `15 check(s) failed`. Each one is a `MISSING` companion skill under `~/.agents/skills`, because the fetchers were stubs. No radin file failed.
- `thermo-nuclear download failed` prints on each install and update for the same reason. radin's own files are unaffected.
- Uninstall leaves `opencode.json` with `"external_directory": {}` and the ponytail plugin entry, and leaves an empty `AGENTS.md`. The plugin entry belongs to the companion.
- Each update writes one more `~/.radin/backups/opencode.json.<stamp>.bak`.
