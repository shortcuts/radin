# Review instructions

Failure in this repo means radin writes, overwrites or deletes a file on the user's machine that it does not own, or a test touches the real device setup. That is always Important.

- A claim about behavior needs a file and a line as evidence.
- If a bug is part of a pattern, say so, so every case gets fixed.
- When `src/install/`, `wire`, `update` or `uninstall` changes, check it against the write exceptions in `docs/agents/DECISIONS.md`.
- When a `SKILL.md` or `lib/*.md` changes, check it against "Writing prose for agents" in `AGENTS.md`.
- Skip `Cargo.lock`, `CHANGELOG.md`, `docs/**/*.svg`, and anything `make check` already checks.
- Style and naming are a Nit. Report five of those at most.
