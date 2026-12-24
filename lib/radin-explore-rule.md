# Explore rule

The one rule for which tool answers which question. `src/prompt.rs` writes
the fence into the execution, debug and factfind prompts at the `EXPLORE_RULE`
token. `radin-plan` and `radin-review` read this file. It names no graph tool
verb ([why](../docs/agents/DECISIONS.md#limits-of-the-codebase-memory-mcp-bracket)).

```
Explore with these tools, in this order:
<!-- host:claude -->
- Load the `codebase-memory-mcp` and `fff` tools with `ToolSearch` before
  first use.
<!-- /host -->
- A question about a symbol, its callers, or what a change reaches goes to
  `codebase-memory-mcp`'s MCP tools. Skip the per-file coverage check that its
  notes ask for: it costs more than reading the file.
- A file name, a literal string, a config value or a non-code file goes to
  `fff`'s MCP tools. Grep is only for a path outside the git repo, which `fff`
  does not index. Ask for zero context lines when you need only the matches.
- A graph hit is a pointer: read the file before you cite or edit it. A caller
  list or an empty result can miss calls, so confirm it with `fff`.
```
