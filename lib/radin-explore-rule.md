# Explore rule

The one rule for which tool answers which question. `src/prompt.rs` writes
the fence into the execution, debug and factfind prompts at the `EXPLORE_RULE`
token. `radin-plan` and `radin-review` read this file.

```
<!-- host:claude -->
Load the `fff` tools with `ToolSearch` before first use.
<!-- /host -->
Search file names, symbols, callers and literal strings with `fff`'s MCP tools.
Grep is only for a path outside the git repo, which `fff` does not index. Ask
for zero context lines when you need only the matches. Read the file before you
cite or edit it.
```
