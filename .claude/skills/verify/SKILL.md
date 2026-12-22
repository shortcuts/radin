---
name: verify
description: Use to check a change before committing, by running the built radin binary the way a user does in an isolated sandbox.
---

# verify

## Build the sandbox

1. In the radin repo, run `cargo build -q`, then `S=$PWD R=$PWD/target/debug/radin`.
2. Make a sandbox. The stubs stand in for every tool `install` calls, so no run reaches the network or the real setup:

   ```sh
   T=$(mktemp -d); mkdir -p "$T/home" "$T/bin" "$T/repo"
   for n in brew mise curl npx claude codex opencode codebase-memory-mcp; do ln -s /usr/bin/true "$T/bin/$n"; done
   export HOME=$T/home XDG_CONFIG_HOME=$T/home/.config CODEX_HOME=$T/home/.codex CLAUDE_CONFIG_DIR=$T/home/.claude PATH=$T/bin:/usr/bin:/bin
   unset OPENCODE_CONFIG
   ```

3. Run `$R` in that shell. Run `cargo` and `make` in a shell without the exports: the sandbox `PATH` has no `cargo`.
4. Make a new sandbox per scenario. An earlier install changes what the next one does.

## Run the proof for the change

| Change | Run | Negative case |
| --- | --- | --- |
| `install`, `wire`, `update` | `$R install --yes --only claude,codex,opencode </dev/null`, then `$R install --update --yes </dev/null`, then `find "$HOME" -type f` | `--only nohost` exits 2. A key you write to `$HOME/.claude/settings.json` before install survives. |
| `uninstall` | Install, then `$R uninstall --dry-run`, `$R uninstall`, `find "$HOME" -type f` | The same settings key survives |
| `backlog`, `state` | In `$T/repo`: `git init -q && git -c user.name=v -c user.email=v@v commit -q --allow-empty -m init`, `echo body \| $R backlog add fix "A title"`, then the changed verb | `$R state task-done nope abc` exits 3 |
| `prompt` | Install, add a task in `$T/repo`, run `$R prompt execution <id>`, then `cat` the `prompt` path it prints | `$R prompt execution nope` exits 1 |
| `context` | `$R context`, and `cargo run -q -- context --check` in `$S` | The check exits non-zero past a ceiling |
| Skill or lib text | `RADIN_ASSETS=$S $R install --yes --only <host> </dev/null`, then read `$HOME/.claude/skills/<name>/SKILL.md` or `$HOME/.radin/hosts/<host>/lib/<file>` | A string from `lib/forbid-<host>.txt` in the source makes `install` exit 1 |
| TUI | `cargo test --test tui --test tui_pty`, then `make screenshot` | `$R </dev/null` exits 1: no terminal |

- **Use `install --update`, never `radin update`.** `radin update` downloads the release installer and does not test your build.
- **Expect companion warnings.** Under the stubs, every companion fails and `radin doctor` exits 1 with `MISSING` lines. Judge only radin's own files.
- **Publish the screenshot.** `make screenshot` rewrites `docs/img/tui.svg` and needs npm. Publish the SVG as an artifact. When npm is unreachable, report that you saw no frame.
- **Spend no model calls.** Never run `radin eval run --yes` or `claude -p`.

## Report

**Reply:** each command you ran, its exit code, the output lines that prove the change, and the negative case with its output.
