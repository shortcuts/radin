---
name: verify
description: Use before committing a change, to run the checks that cover it and catch the usual mistakes.
---

# verify

Run the checks that cover the change, fastest first. Fix the first failure before you run the next check.

| Check | Command |
| --- | --- |
| One test file | `cargo test --test <file>` |
| Format and lint | `make lint` |
| Static checks and the context ceiling | `make check` |
| Full suite (the gate) | `make test` |

## Watch for

- A skill or lib change: run `make golden`, and keep `radin context` totals flat or lower.
- A new, renamed or removed shipped file goes in `SHIPPED`.
- A test runs under an isolated `HOME` through `Sandbox`, never the real setup.
- `radin update` installs the release, not your build. Use `radin install --update`.
- `tests/tui_pty.rs` timing tests can fail under heavy load. Rerun them alone.

**Reply:** each command you ran and whether it passed.
