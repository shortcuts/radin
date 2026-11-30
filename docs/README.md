# Documentation

Two audiences, two places.

## For people

| You want to | Read |
| --- | --- |
| Try radin step by step | [Tutorial](tutorial.md) |
| Install, update or uninstall | [Install guide](install.md) |
| Set up Codex or opencode | [Codex](hosts/codex.md), [opencode](hosts/opencode.md) |
| Do one specific thing | [How-to guides](guides.md) |
| Look up a command, field or key | `radin help`, `radin backlog help`, `?` in the TUI |
| Understand the design | [How radin works](how-it-works.md) |

## For agents and maintainers

[`agents/`](agents/) holds what an agent needs to edit this repo.
Rules for agents sit in [`../AGENTS.md`](../AGENTS.md). Tools read that file at the repo root.

| File | Holds |
| --- | --- |
| [agents/DECISIONS.md](agents/DECISIONS.md) | Each constraint with its reason |
| [agents/lifecycle.md](agents/lifecycle.md) | Flow diagrams of skills, run loop and task status |
| [agents/host-signoff.md](agents/host-signoff.md) | The manual sign-off of each host |
