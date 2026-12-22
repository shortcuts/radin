# Decisions and constraints

This file holds what the code cannot say: a decision and its reason. The code says what radin does:

- **Flow:** [lifecycle diagrams](lifecycle.md).
- **Who calls what:** the codebase-memory-mcp graph.
- **CLI verbs and exit codes:** `radin help`, `src/backlog/usage.rs`, `src/state/help.txt`, `src/scope/help.txt`.
- **Shipped files:** `SHIPPED`. **Plan template:** `skills/radin-plan/SKILL.md`.

A new rule goes here as one bullet: the rule, then `**Why:**`. It follows `lib/radin-doc-rule.md`.

## Platform and install

- **macOS and Linux only.** No Windows.
- **One Rust binary, and `install.sh` stays shell.** **Why:** the old bash CLI needed bash 3.2 for macOS. `install.sh` runs before the binary exists.
- **The stack is opinionated, and each companion install is advisory.** radin installs every companion with no per-tool question. **Why:** a skill that delegates to a missing tool cannot work, and a failed companion must not stop radin's own install.
- **Host text lives in whole-line host blocks, checked against a forbid list with a baseline that only shrinks.** **Why:** whole-line markers keep the source plain text with no blank-line residue. The baseline lets existing Claude-only text stay until its entry wraps it.
- **The installer asks every question before the first write.** It asks hosts, models, parallel lanes and package manager, never effort. **Why:** a question asked mid-install cannot be revisited, and a cancel there leaves a partial install. The models answer changes what a run does. Installing `rtk` through a package manager the user does not run adds one they never chose. Each answer lives in the manifest, so `radin update` asks nothing.
- **The numbered fallback has no back key.** **Why:** scripts and CI feed answers in a fixed order, and a back key means nothing without a keyboard.
- **Never vendor or fork a companion.** radin reaches each tool through its existing install path.
- **`make test` fails when a real config checksum changes.** **Why:** a test run under a `CLAUDE_CONFIG_DIR` of symlinks once overwrote the user's real `settings.json`. It lost hooks, statusLine, permissions and plugins, and later installs snapshotted the bad file. A fix to one test file did not hold, so the guard covers the whole suite.
- **release-please dispatches the release workflow on the tag it creates.** **Why:** a tag pushed with `GITHUB_TOKEN` starts no workflow, so a release once shipped with no assets. **Accepted cost:** `releases/latest/download` returns 404 while the upload runs.
- **Install hides ponytail's band when its flag file is absent.** **Why:** the band is noise for most radin users, and `/ponytail band on` brings it back.
- **The pstack skills (`unslop`, `technical-writing`, `sharpen`, `reframe`) and the agents companion skills are fetched unpinned from upstream, with `disable-model-invocation` removed.** **Why:** upstream edits should reach the agents, and `radin-record` invokes `sharpen` and `reframe` on a vague item. **Accepted cost:** they change agent behavior without review. Three guards bound it: the download must start with frontmatter, radin skips a directory it does not own, and a failure only warns. Codex and opencode have no Claude plugin, and caveman's opencode installer omits `surgical-patch`, `safe-refactor` and `lean-build`.
- **radin's home is `~/.radin`, with one render per host beside one shared set of host-neutral files.** **Why:** each host needs its own render of each `.md`, and `~/.claude` belongs to Claude Code. Repo-side state is shared by every host.
- **`--only` adds hosts. A host installed earlier and not picked keeps its files and manifest entries.** **Why:** the README installs one host per command, and a dropped host left files that `uninstall` no longer knew.
- **Host selection never falls back silently.** **Why:** a run without a terminal must install what it installed before, and a typo in `--only` must not install claude by mistake. A host whose CLI is missing still gets radin's own files.
- **The installer checks every target before the first write and moves nothing without `--force`.** An edited file is kept and reported on every run. **Why:** the user owns `~/.claude` and `~/.agents`. A backup beside a skill would load as a second skill of the same name, so backups go to `~/.radin/backups`. `~/.radin/lib` and `bin` stay overwritten because they are radin's own.
- **`--dry-run` and the real run read one list of owned paths.** **Why:** a second list would drift from the first.
- **The manifest records a digest per owned file.** Uninstall acts on a path only when its digest matches, or with `--force`. **Why:** uninstall must remove only bytes radin still owns.
- **`SHIPPED` is the one list of shipped files, embedded at build time.** **Why:** the release ships one binary and no source tree, and the binary must act on a broken install.
- **Doctor judges shipped files from `SHIPPED` and the filesystem, not the manifest.** **Why:** a stale manifest must never produce a false OK. The host list is the exception: `~/.agents/skills` exists on machines that never chose that host.
- **Uninstall aborts on an invalid manifest, and never deletes a file radin never owned, even with `--force`.** It removes directories only with `rmdir`. **Why:** deleting by a half-read file list is unsafe, and a foreign file in a radin directory keeps the directory. A skill runs the CLI without a terminal, so it asks from the dry-run output first.
- **Doctor reports Codex hook trust and the Codex skills listing as notes, and a digest mismatch as a failure.** **Why:** Codex stores trust as a hash it computes itself, and the skills probe has never run against a live Codex. A changed file is what the digests exist to find.
- **No shipped file states the CLI path, a model, an effort or the lib path literally.** `radin install` resolves each token and fails when one survives. **Why:** each differs per machine, and the Read tool takes no `$HOME`. Effort stays empty: a default changes only after a before/after on tokens per task with `clean%`, failed rate and debug rate not worse.
- **`radin update` is the one update path and needs no model.** A host whose render fails stays untouched and stays in the manifest. **Why:** the next update retries it. A host dropped from the manifest turns its own files into unowned ones.
- **Install the whole companion, then bracket its destructive write.** **Why:** codebase-memory-mcp [#1200](https://github.com/DeusData/codebase-memory-mcp/issues/1200) replaces the whole `SessionStart` array and drops other tools' hooks. Keep the bracket after the fix: it then prints `INTACT` and catches the next regression. Apply the same test to any future companion.
- **radin registers `fff` as each host's MCP server through the host's own command, and never rewrites an existing entry.** **Why:** upstream's installer only prints the wiring, and the explore rule sends every file search to `fff`, so a missing server fails every leaf's search. Each CLI owns its config format. radin upgrades the binary on every install, so the server's own update check only adds latency.
- **A source edit that changes the Claude render commits new golden sums.** **Why:** the sums prove that Claude users see the same text after a change.
- **Codex and opencode companions run after the companion installers.** **Why:** the per-host step runs during the render, before `rtk` and codebase-memory-mcp exist.
- **radin edits no Codex config and only backs up `hooks.json`.** **Why:** the Codex `hooks.json` shape is unverified, and no Codex binary was available to test the codebase-memory-mcp step against #1200. The backup is the only guard.
- **Trusting new Codex hooks is the user's step.** **Why:** Codex asks the user to review new hooks once in `/hooks`.
- **opencode agent files come from their own template, with no tools array, and deny `question` and `task`.** **Why:** Claude's tools array stops opencode 1.x booting ([caveman #386](https://github.com/JuliusBrussee/caveman/issues/386)), and a leaf that cannot ask or spawn cannot hang the router.
- **The opencode allow rule goes in last, and an unsafe config gets the rule printed instead, unless the config already holds it.** **Why:** other installers write that config too, so the last write is the restore. A JSONC or hand-shaped config is the user's.
- **A selected host whose CLI is missing fails open.** **Why:** the user chose the host, and a missing CLI is a setup gap, not a reason to stop.
- **Codex and opencode share one agents render.** **Why:** both read `~/.agents/skills`, so a copy per host would load twice.
- **The agents render passes `--host agents` on every CLI call.** **Why:** Codex sets no marker radin can check.
- **`update`, `uninstall` and `doctor` act on every installed host.** **Why:** one run per action keeps a multi-host install from repeating setup per host.
- **Host support counts as stable only after offline tests, `make verify-hosts` and a manual end-to-end check.** `verify-hosts` runs the real CLIs standalone, with stubs and one `HOME` per host. **Why:** offline tests cannot show that a real CLI loads radin's files. Without `--standalone`, opencode reaches the user's background service and real config.
- **Every install re-runs each companion installer, even for a present companion.** **Why:** every source tracks upstream `main` or `latest`, and a skip-when-present install left users on stale companions. The cost is minutes per run instead of seconds.
- **One crate at the repo root, with no workspace.** **Why:** one toolchain entry point for `make lint`, `make check` and `make test`.
- **The Claude Code Stop hook runs `make stop-gate`, which runs `make check test` only when `CLAUDE_CODE_REMOTE` is `true`.** **Why:** hooks run outside the sandbox, and the gate lives in the Makefile because `install.sh` is the only shell file.
- **`.claude/settings.json` denies edits to the Stop gate, `REVIEW.md`, `.radin/backlog/` and itself.** **Why:** an agent that can edit its own gate can pass any task, and a prompt rule is gone after a compaction.
- **The binary embeds the host rule tables.** **Why:** it needs no installed `.txt`, and the golden sums prove it renders the same bytes.
- **JSON config edits keep key order and number text, and re-encode string escapes.** **Why:** a hand-rolled raw-text tree would be more code. **Accepted cost:** equal JSON can differ in bytes after a write.
- **Install moves `~/.claude/.radin` to `~/.radin` once, through a staging name, only when the old directory holds a radin manifest.** A foreign `~/.radin` or a leftover staging directory aborts before any write. **Why:** a cross-device `mv` copies, then deletes, so a half copy must never pass the manifest test. The staging name makes the last step a same-directory rename.

### Writes outside radin

`radin install` writes only radin's own named files, with twelve exceptions:

1. The `<!-- radin:begin -->`…`<!-- radin:end -->` block in `~/.claude/CLAUDE.md`.
2. The `radin wire` snapshot (kept in `~/.radin/backups`) and restore of `settings.json` and `~/.claude.json`.
3. The `skills/<name>/SKILL.md` of each pstack skill (`unslop`, `technical-writing`, `sharpen`, `reframe`). `radin install` fetches each from upstream and overwrites one only when `manifest.json` lists it as radin's own. It also writes the skills of `lib/companion-skills.txt` into `~/.agents/skills`, and overwrites one only when `manifest.json` lists it in `agents_skills`.
4. `skills/radin-execute`, `skills/radin-implement` and `skills/radin-run`, renamed to `radin-batch` and `radin-do`. `radin install` removes one only when its `SKILL.md` still has radin's own `name:` line.
5. `skills/thermo-nuclear`. `radin install` removes it only when the fresh `thermo-nuclear-code-quality-review` copy is ready.
6. `.ponytail-band`. `radin install` writes `off` only when the file is absent, so ponytail's band starts hidden.
7. Two `Read(//…/.radin/**)` strings in `permissions.allow` of `settings.json`. `cbm::allow` adds them and `cbm::unallow` removes exactly those strings and the two legacy `Read(//…/.claude/.radin/**)` ones. `cbm::unallow_legacy` removes the legacy pair alone, after a migration. No other key or rule changes.
8. `~/.claude/.radin`. `radin install` moves it once to `~/.radin` with `mv`, only when it holds a radin manifest, through `~/.radin.migrating`. A foreign `~/.radin` or a leftover staging directory aborts before any write.
9. `--force` moves an unowned or edited radin-named path to `~/.radin/backups` with `mv`, then installs radin's file. It runs no `rm` there. Without `--force` that path stops its host or stays as the user left it.
10. The `fff` MCP server entry. `radin install` adds it through `claude mcp add -s user` and `codex mcp add`, and writes `mcp.fff` into the opencode config, only when the host has no `fff` entry. `manifest.json` records each one it added as `fff:<host>` in `companion_tools`, and `radin uninstall` removes only those.
11. `~/.radin/registry.json`. `radin install` removes it, because no code reads it. It is a leftover of the shell version.
12. One `hooks.PostToolUse` entry in `settings.json`, with matcher `Edit|Write|MultiEdit` and command `<home>/.radin/bin/radin hook comments`. `radin install` keeps one copy and replaces another home's copy. `radin uninstall` removes only that entry. **Why:** the main thread writes comments with no checkpoint, and the comment rule reached only leaf prompts and review. The hook shows `lib/radin-comment-rule.md` with the comment lines an edit adds.

The **Why:** of each exception is its bullet above.

### Limits of the codebase-memory-mcp bracket

Read these before you change `src/cbm/config.rs` or tell a user they are covered.

- **Two files, one client.** The snapshot covers `~/.claude/settings.json` and `~/.claude.json`. Every other client upstream configures takes its write unbracketed. Never claim radin protects a config it did not copy.
- **Install adds two `Read` rules for `~/.radin/**`, and no Bash rule.** **Why:** skills and leaves read lib files from outside the repo, and Claude Code asked before each read in every repo. A shell grant would cover far more than radin ships.
- **Restore, not rollback.** It adds back entries the snapshot had and the file lacks. It never deletes an upstream entry: `codebase-memory-mcp uninstall` does that.
- **Upstream's own entries are never restored.** **Why:** upstream rewrites those spellings between versions, and restoring an old one pins a dead path in `SessionStart`.
- **A hook command naming a missing path is pruned, whoever wrote it. A bare name is never pruned.** **Why:** a `~/.claude` shared between machines carries the other machine's `$HOME`. A bare name resolves against Claude Code's `PATH`.
- **Doctor fails on a hook command that is neither on `PATH` nor an executable path.** **Why:** a leaked test fixture left a bare command that failed every session start while doctor said OK. Prune stays path-only because it deletes.
- **Upstream's hook scripts are moved, never deleted.** **Why:** they bake in an absolute path, and upstream writes them again for this machine.
- **A hook command must be an absolute, unquoted path.** **Why:** measured on Claude Code 2.1.236 and 2.1.24x: a single-word command is spawned verbatim, so `~/...` and a quoted path die with `ENOENT`.
- **Newest snapshot wins.** That is right after an upstream update and wrong for rebuilding a much older config.
- **Snapshots are the user's data.** They can hold `env` values. radin never deletes one.
- **Uninstall is asymmetric.** Upstream's skill, agents and hooks are upstream's to remove.
- **`radin hooks mcp` writes a machine-specific binary path.** Say so when a user asks about committing `.mcp.json`.
- **A symlinked `~/.claude` is handled, not covered.** **Why:** upstream refuses to write under one and exits 0 ([#1722](https://github.com/DeusData/codebase-memory-mcp/issues/1722)). A user's own `CLAUDE_CONFIG_DIR` is left alone.
- **Upstream runs with `SHELL=/bin/sh`.** **Why:** its PATH step exits 1 under fish or bash, and the run would end `PARTIAL`.
- **An upstream exit 0 does not prove configuration.** radin checks for the hook and the MCP entry by name, so an upstream rename reads as absent until the check changes.
- **Install raises each codebase-memory-mcp hook timeout to 10 s and never lowers one.** **Why:** upstream writes 5 s, and on a 248 MB graph Claude Code cancelled about 1 in 5 session-start hooks.
- **One file says which tool answers which question.** **Why:** five paraphrases drifted apart, and only some said to confirm an empty graph result with Grep.
- **The CLAUDE.md section check is not locked.** **Why:** no duplicate has a traced cause, a lock adds state to fix a guess, and a duplicate section costs only prompt tokens.
- **MCP tool names exist in one file, and each must exist in upstream's MCP Tools table.** Prose names the server, never its verbs. **Why:** a wrong name costs a failed call in every sub-agent. No test pins this, so review does.

## Skills and sub-agents

- **A companion skill name is a token, spelled by one table per host.** **Why:** a name then lives in one place per host. The instruction format on the agents hosts is not settled.
- **Every entry point is a skill.** **Why:** Claude Code removes `AskUserQuestion` from every sub-agent, and a sub-agent's prose reaches only the calling session. A skill runs in the user's thread, asks, accepts interruption and resumes from disk.
- **A sub-agent is a leaf.** **Why:** a leaf sent into a skill that asks in prose, launches a workflow or waits on a background agent ends with no `STATUS:` line, and its task hangs `in_progress`. A leaf that needs a fact gets radin's own synchronous fact-finder. A decision goes to the router.
- **Background sub-agents keep `Agent` in their tool set.** A depth-1 background sub-agent still delegates.
- **On the claude host, no prompt sets `run_in_background`.** **Why:** fork mode removes the parameter. The router treats a dispatch that returns nothing as unfinished.
- **On the claude host, a leaf never waits on a background run, and the router runs one cron heartbeat per session.** **Why:** a sub-agent gets no background notification, so a leaf that ends its turn waiting is never woken, and the router's turn ends with no wake source. One session lost 7 hours this way. Cron is native and starts no process. One job, not one per task: per-task jobs fired at the same minute, and each fire ran its own `ListAgents`.
- **The agents loop dispatches blocking, with no heartbeat.** **Why:** a blocking dispatch returns only when the leaf ended, so no notification is pending.
- **The agents leaf contract omits `Workflow`, `Monitor` and the 4-minute rule.** **Why:** they are Claude notification tools and a Claude cache limit.
- **A leaf keeps each tool call under 4 minutes and polls a longer run.** **Why:** a sub-agent gets a 5-minute prompt cache. In 696 measured leaves, 130 waits hit the Bash timeout, and each re-wrote the whole context: 20.6% of all leaf cache writes. A poll reads the cache at about 0.05× the input price, and a re-write costs 1.25×. A 1-hour TTL bills every write at 2×.
- **The agents host asks through one ask rule.** **Why:** Codex Default mode refuses its structured question tool, and one file keeps the cap and fallback in one place.
- **On the agents host, a sub-agent inherits the parent's model and effort.** **Why:** the agents hosts give the dispatch no model parameter.
- **radin ships no background agent.** `claude agents` or `/bg` runs `/radin-batch` unchanged.
- **`radin-plan` runs in whichever context calls it.** A non-interactive caller takes the non-destructive path.
- **`/radin-uninstall` and `/radin-stats` are not model-invoked.** **Why:** a model-invoked description loads into every session and sub-agent.
- **`/radin-teardown` is a flag the loop honors.** **Why:** the stop must reach the loop without killing a leaf mid-commit, and it must not outlive its run.
- **The router holds the backlog at low resolution.** It carries ids, titles, order and exit codes. Every zoom (a task body, a plan, a diff, code) belongs to a leaf, which hands back one `STATUS:` line.
- **A lint pins every delegated skill name to a shipped or installed skill.** **Why:** a wrong name fails silently in a leaf.
- **The execution prompt names `/ponytail:ponytail` and never invokes it.** **Why:** ponytail's SubagentStart hook injects the ladder, and invoking it loaded the text twice. The hook is load-bearing, so install enables a disabled ponytail plugin.
- **Cold paths live in on-demand files.** **Why:** a `SKILL.md` sits in the user's context for the whole session.
- **`radin context` measures any repo with no network and no API key, and hands the audit its evidence.** **Why:** a model that greps by hand misses cases and reports a lead as a fact. It counts files only, so its total is a floor.
- **`radin context --check` gates the static context, and `radin stats` measures the real load.** **Why:** the gate runs without a session and catches growth in review. The measure shows what a route costs in practice.
- **`radin stats` reads an agent-team teammate's usage from its own transcript.** **Why:** a teammate sends no notification, so a 25-agent run showed no finished radin role.
- **The router dispatches a leaf prompt by path, never by text.** **Why:** echoing a 6 KB prompt as an `Agent` argument costs output tokens on every dispatch.
- **The agents render of a `SKILL.md` keeps only `name` and `description`.** **Why:** the [Agent Skills spec](https://agentskills.io/specification) allows no other field, and Claude Code needs two more.

### One rule, one file

What an audit checks prose against:

- **One statement per audience.** A fence in `lib/radin-prompt-<kind>.md` is read only by its sub-agent, so a fence copy is a payload, not a duplicate. A rule every leaf states lives in `lib/radin-leaf-contract.md`. Code comments, tests and docs each have one rule file: `lib/radin-comment-rule.md`, `lib/radin-test-rule.md`, `lib/radin-doc-rule.md`. A lint fails on a new sentence of 8 or more words stated twice.
- **The code owns deterministic behavior.** Prose names the verb and its exit codes, never what the verb computes.
- **Cross-skill rules live in the radin block of `~/.claude/CLAUDE.md`.** It costs no file read.
- **Reporting your own actions is not orchestration.** The bar for a new verb is deriving data from CLI output: filtering, sorting, joining, counting.
- **The caller declares non-interactivity.** The skill states only the branch defaults a reader cannot derive.

## State and data

- **State lives in the consumer repo, shared by every host.** **Why:** a hashed per-user path made the agent trust an opaque mapping, and a per-host directory hid one host's backlog from the other.
- **Telemetry is global, one record per event, and a failed write never fails its caller.** **Why:** one grep shows patterns across repos, and a record must not block the run that makes it.
- **All state is JSON Lines.** **Why:** each file is append-friendly, and an edit to one entry never risks another.
- **A mutating verb re-serializes only the entry it changes and writes the index once through a rename.** **Why:** every other line stays byte-identical, and a failed write leaves the index intact.
- **`radin state` reaches backlog, telemetry and prompt only through the CLI text a caller types.** **Why:** the CLI text is the contract, so `state` needs no Rust API from them and a test stubs the seam.
- **One file per task, and its path is always read back from the index.** **Why:** a composed or cached path breaks when the task moves epic.
- **An epic is one directory level with a description and a dependency list, and no index line.** **Why:** an epic row would be dispatched as a task. No epics inside epics, and task ids stay unique across epics.
- **Every entry belongs to an epic, `maintenance` by default.** **Why:** a loose task has no shared context, and the CLI owns the fallback so no agent spends a step on it.
- **An epic pruned when its last task closes keeps its description in `backlog/pruned-epics/`, and `add` or `epic-move` into it restores the epic.** `epic-remove` keeps no record. **Why:** a follow-up filed after the last task of its epic landed was refused with `no such epic`.
- **A task id never changes.** **Why:** dependencies, plan pointers and branches all key off it.
- **A value a parser reads is an index key, never a `**Label:**` line in the body.** **Why:** a markdown parser fails silently. A misplaced colon once yielded no criteria, and a leaf reported success against nothing. Sorting must also not read every task file.
- **A sentence written for a model is a `**Label:**` line in the body.** Each binds the next sub-agent that reads the task. A `Fact` labeled `guess`, or unlabeled, is a lead to check.
- **Priority is a Fibonacci value set at record time, and no verb defaults it.** **Why:** seven choices are a smaller decision for an agent than an unbounded integer, and a batch-time guess must stay a flag, never a write.
- **`list` orders by priority, and the TUI loads creation order.** **Why:** priority order is the contract the prioritization rule reads, and a TUI mutation must move no row.
- **`order` composes the execution order and stores nothing.** An inferred rank or dependency arrives as a flag it validates. **Why:** the index stays the human's.
- **`radin-record` keeps the whole backlog in order, and edits priority and dependencies without asking.** It never rewrites an existing entry's text. **Why:** on a backlog of 47 tasks over 8 epics, the human could not keep the order in mind, and the batch interleaved epics. A confirmation gate would stall the capture, and the reply reports every change.
- **An epic dependency expands in memory to task edges, and every write rejects a cycle through the expansion.** **Why:** stored task edges go stale with every move, and a cycle that only the expansion shows deadlocked the run.
- **The overlap check reports a missing or stale graph as a gap, not as overlap.** **Why:** the scheduler treats non-zero as overlap, and a gap is a setup bug the user must see.
- **The symbol tier of the overlap check follows call edges one hop, over code files only.** **Why:** the graph does not track docs, so a gap rule over every path would fire on every docs epic.
- **The lane scheduler holds an epic only when one of its tasks names a file that a task of a running epic names.** Symbol and directory overlap never hold it, and an epic whose tasks name no file starts. **Why:** the LLM overlap judge said yes to 118 of 157 epics and cost 12% of all sub-agent tokens to predict a conflict the merge leaf resolves anyway. Earlier, lanes rarely ran together when every parent directory counted as shared.
- **A dependency resolves like `find`, and a miss, a several-match, a self-reference or a cycle is rejected at write.** **Why:** an unresolvable dependency stalls the run instead of failing the write.
- **The host selects skill names and the prompt render, never the state directory.** **Why:** one backlog serves every host.
- **`created` and `branch` are provenance, and no verb rewrites them.**
- **Acceptance criteria are never synthesized.** **Why:** a synthesized criterion measures the work against radin's own guess. An entry with no criteria cannot be recovered by the router's reconstruction.
- **The CLI owns every deterministic operation, and skills supply judgment.** **Why:** the model re-derived ids, order and lookups from prose every run.
- **A state verb answers one step a caller takes.** **Why:** a verb nobody calls is one more thing a model can reach for.
- **Every verb resolves the namespace from the current directory.** **Why:** a router that carried the path re-sourced it on every call, and one run wrote its own script to do it.
- **Read verbs fall back to the main checkout's index from a worktree with an empty one. Write verbs never do.** **Why:** `radin-review` in a user's worktree died on "no backlog", then ran with no spec.
- **A leaf saves its `STATUS:` line with `task-status`, and the router runs `task-report <id>` without it.** **Why:** a router that retypes each 2 to 3k-character line pays it as output and keeps it in context for the rest of the session.
- **`task-report` prints the user's whole message about a task, and the router adds none.** **Why:** a router that wrote its own recap and slot list spent about 13k tokens a session repeating the leaf.
- **`task-report` ends in one `next` line, and the router routes on that line alone.** A dirty tree is committed as a wip commit and the task retries, whatever the `STATUS:` claimed. **Why:** a leaf that stops before its commit has still done work, and a stash hides it. One writer for index fields keeps metadata writes out of leaf prompts.
- **A stalled task never asks the user.** It stays on the backlog with a progress note and its work in a wip commit. **Why:** the user decides at record time. After that only irreversible work, or an entry with no basis to choose, is theirs. A process fault is not.
- **A `BLOCKED (DECISION)` parks its task and never ends the run.** The run end asks the parked questions once. A question about irreversible work still asks at once. **Why:** the loop once stopped at the first question, which idled all ready work: 11 runs of one task each, with 28 dependency cascades behind them.
- **A task whose last progress or decision line is a deferral is skipped until the user retries it.** **Why:** owner-deferred entries were planned and blocked again every batch, 5 or more times each.
- **A leaf settles every choice itself and names it in `chose:`.** It blocks only on an action only the user can take. A planner blocks only for irreversible work or an entry with no basis to choose. **Why:** decisions are settled at record time and the batch runs unattended. Planners that reported every open choice were the main source of blocks: in one repo, 11 runs in two days finished one task each because the next plan blocked.
- **A leaf's final message is its `STATUS:` line alone, with any closing note inside it.** **Why:** the router acts on the last line, and notes printed mid-batch reach no one who can act.
- **One verb claims a task, and attempts cap at 3.** Only a new plan or the user's retry resets them. **Why:** a crash loop must not burn tokens forever, and nobody may rebuild a plan to dodge the cap.
- **A task's absence from the steps file means it is complete.** **Why:** the excluded set must not have to survive in context across phases.
- **A blocked entry stores its reason as a field, and the note is human text.** **Why:** routing on a note prefix let the model write the prefix by hand, and dependency blocks thawed and blocked again once per session.
- **A deferred entry stays blocked across runs, and the run start asks one yes/no question for all of them.** **Why:** resetting it to pending each run made the router ask again and claim it.
- **Every waiting entry is settled before execution.** **Why:** the steps file is rewritten every run, so an unanswered entry would restart without its decision.
- **Open decisions are grilled once, in the router, before the first dispatch.** **Why:** a leaf cannot ask, so a decision it meets blocks the task. A refine sub-agent per task read every task to find nothing, because recording and planning already apply the Fact versus Decision test with the user present.
- **The run end asks one question per waiting entry, with blocking as the only way out, and turns every failure or gate result needing a choice into a question.** **Why:** a `Later` option left owner-gated tasks blocked for days, and a bulleted list made the user ask for questions at every run end.
- **The one debug pass is a flag on the steps entry.** **Why:** a router counter does not survive a resume or a compaction.
- **`task-done` validates the hash first, then writes facts, completion and removal in that order.** **Why:** the hash comes from a leaf's free-text line, so nothing else checks it. The order is crash-safe. Completion keeps the title because the entry is deleted.
- **`prepare` is the only place the tree and branch become git commands.** It commits a dirty tree first. **Why:** a model that sees the options can talk itself past a `no`, and a leaf must never commit or revert work it did not write.
- **The journal is forensics, never control flow, and radin never truncates it.** **Why:** an agent whose context compacted can rebuild what the session did.
- **Every journal line carries the run id, with new keys before `event`.** **Why:** readers match on `event` and `id` and on the end of `detail`, and `attempts` resets, so it cannot number dispatches.
- **A task is done when its commit is on the base branch or its lane branch.** **Why:** a task done on a side branch with nothing tracking it is orphaned work. A skipped merge phase once left a done task absent from main.
- **The report counts a task that landed with a follow-up in its own bucket, never as succeeded.** **Why:** failed tasks once printed as succeeded, which hid the open follow-up.
- **A task's long evidence goes to its facts file, and completion appends its `Fact` lines there.** **Why:** deleting the entry would lose them. A leaf gets its own task's material and nothing more.
- **A plan has a fixed shape, checked by code at write time.** A doc-only change entry needs no `You see:` line. **Why:** the plan review spends no tokens on shape, and doc entries sent planners into rewrite loops.
- **A missing check word warns, and only a check reported as `fail` downgrades the line to `INCONCLUSIVE`.** **Why:** the agent did the work, and the CLI once parked it over a missing word. A structured clause is machine-checked where free text is not.
- **radin enforces no live check.** Each repo defines its live checks, and an agent extends the harness when none can observe a behavior. **Why:** a mandated live box made agents wait for a human step where a pty harness could run the check.
- **The Phase 5 summary is CLI text, and the router writes only the succeeded list.** **Why:** the full per-task text made the final message about 19k characters, and a router-written count once hid a failed task.
- **`install.sh` is a stub that runs the release installer.** **Why:** an old `radin update` fetches `install.sh` from `main`, so an old install reaches the binary only that way.
- **The manifest is rewritten on every install, and only `--update` reads it.**
- **`src/` writes JSON with `serde_json`, never with `format!`.** **Why:** the bash port escaped by hand and matched lines by substring, and each new field copied that pattern. A parsed read also ignores key order and a key name inside a value.

## The run loop

- **A leaf files a missing prerequisite as a task, and the CLI checks a plan's existing symbols before dispatch.** **Why:** tasks blocked repeatedly on symbols another task was to create, and each block needed transcript reading. Three filings per dependent bound the loop.
- **The run start shows one epic triage table for loose tasks, applied on one approval.** **Why:** the lane scheduler needs every task in an epic, and one approval keeps a legacy backlog of 20 loose tasks from stalling the run.
- **A dispatch name is at most 64 characters.** **Why:** the Agent tool rejects a longer name.
- **The router makes one startup call and reads a side file only for a line that call prints.** **Why:** each side file read stays in the router's context for the whole session.
- **The run asks no selection question and prints the order of the selected tasks only.** **Why:** a full report of a 35-entry backlog put 9.6k characters into the router for a 6-task run, and a selection question split independent epics across runs. A whole 99-task backlog is too large for one run, so the user names a scope.
- **`steps-init` runs once per session. An entry filed mid-session joins with `state step-add`.** **Why:** `steps-init` resets the session baseline and the gate markers, so a second run dropped 9 finished tasks from the report and repeated the gate review.
- **A scoped run ranks only the unset-priority ids inside its scope, and the Phase 5 report lists only the tasks that ran.** **Why:** a 9-task scoped run had to rank 32 ids, and its summary listed 30 out-of-scope titles.
- **A dependency on an inconclusive task passes when its code is committed, and the dependent's prompt says the check is owed.** **Why:** 40% of blocked events were dependency-only, and 7 tasks idled 1.5 days behind one committed task with an unrun check. The CLI has no basis to judge which check matters.
- **Resume triage is a CLI verb.** **Why:** the retry rule has no judgment, and per-entry calls by the router were error-prone.
- **The router does no per-task verification.** **Why:** a per-task refuter cost an extra sub-agent per success. The leaf verifies its own work and the session gate adds the second look. Do not reintroduce a refuter.
- **radin does not compare a commit's files with its plan, and `AGENTS.md` is not a verification file.** **Why:** in anko 86 of 113 tasks recorded out-of-bounds files, almost all generated sprites and shared docs, and 46 of 59 autopogo verify-edits were routine `AGENTS.md` updates. The leaf's review and the session gate catch scope creep.
- **A task or gate-fix commit that removes tests or asserts on net, or adds a skip or a lint suppression, is journaled as `weakened` and listed in the report. Only removed tests, removed asserts and a skip rate the lane high risk.** **Why:** a gate that asks only for green checks rewards deleting the check, and the gate agent fixes its own reds. Lint suppressions were added in 2-8% of commits across five radin repos, mostly a routine `#[allow(...)]`, so a suppression alone would buy a review round for noise.
- **A task that lands with a commit writes an eval fixture, and `radin eval run` spends model calls only with `--yes`.** **Why:** `completed.json` drops the entry body, so no history was left to replay a prompt edit against. A replay costs 2 x k `claude -p` runs per fixture, and paid calls run only with the user present. A fixture passes only when all k trials pass, because one lucky pass hides a flaky prompt.
- **`radin stats --signals` prefilters user turns by redirect words and keeps the newest 40 per repo and 10 failure notes per repo and event. `/radin-learn` clusters them, and keeps a cluster only with two rows or an explicit rule.** **Why:** every typed turn of every repo would flood the skill's context, and one stray complaint is not a rule. The scan reads this machine's transcripts only, so run it on each laptop.
- **Work only in gitignored paths finishes with no commit, once each path is checked as ignored.** **Why:** ignored work has no commit to name, and the check keeps a leaf that forgot to commit from passing.
- **A planner probes single facts and never rehearses the change.** **Why:** planners of one 12-task run built the changes on scratch copies and ran the smoke suite, then the executor built them again. Planning took 203 minutes and more output tokens than execution.
- **The leaf runs the tests its diff reaches, and a whole suite only when the task, a plan or a repo rule demands it.** **Why:** the full suite was 16 of 21 minutes in one task, and one 12-task run ran a full check 34 times. The session gate runs the whole suite once per batch, because a test the diff graph misses still breaks.
- **A failed check gets three fix rounds, then `FAILED`.** **Why:** a stuck task must never loop. The verify loop and the test rule come from the MIT-licensed [cursor/plugins pstack](https://github.com/cursor/plugins/tree/main/pstack) principles `prove-it-works`, `sequence-verifiable-units` and `test-behavior-not-implementation`.
- **A commit that edits what judges it rates its lane `high`.** Rubrics are read from the commit before the scope. **Why:** a change must not rewrite the rules that judge it.
- **Every task commit carries a `Verified:` trailer, and a missing one is journaled, never failed.** **Why:** the stamp survives in git when `.radin/` does not. Failing a task would punish an old commit style.
- **A high-risk lane's gate also reviews once, after the merge.** **Why:** the gate leaf is a fresh context, and the leaf runs no review of its own. The review only files entries, so a pre-merge review would change nothing. A low-risk lane pays no extra dispatch.
- **The second review finding of a pattern files a backlog entry for a check that fails on it.** `REVIEW.md` is the fallback when no check can. **Why:** a prose rule waits for the next review to catch the mistake, and a lint or test fails on its own. One occurrence is not yet a pattern.
- **The leaf contract bans skip, sleep and retry-until-green for a flaky test.** **Why:** retry-until-green teaches the agent to rerun, so the suite stops measuring the code.
- **Tests and docs each have one rule file, and the execution prompt inlines only the test rule.** **Why:** almost every task writes a test and few edit a doc, so only the test rule earns a place in every prompt. A test that cannot fail on a regression proves nothing, and a doc that restates code drifts from it.
- **A check that is red on the base is fixed in the same task, or filed when out of reach.** **Why:** tasks ended `INCONCLUSIVE` on a red base test, which hid a real bug and blocked every later task.
- **The session gate reviews the session's commits once and files its act-on findings for the loop.** **Why:** the agent fixes its own mistakes with no human step, and one round cannot loop forever. The other findings go to `/radin-review`.
- **The report says "reviewed" only when the gate ran.** **Why:** a gate that files nothing leaves no other mark.
- **The execution leaf runs no review pass on its own diff. The session gate is the one review.** **Why:** a per-step review adds cost with no accuracy gain on current models ([Anthropic, 2026-12-08](https://claude.dev/blog/unhobbling-agent-harnesses/): a per-tool-call reviewer cost 89% more per ticket). The leaf still rates the risk, so a high-risk lane gets its gate review.
- **The execution prompt states completion criteria and limits, not a method.** It keeps the steps whose order matters: `prepare`, the base-failing protocol, the commit and `dirty-check`. A category skill is offered with when it helps, never mandated. **Why:** current models check their own work, and a fixed process or a forced delegation cost 23% to 55% more per ticket with no gain in the same article. The `/radin-plan` review stays, because a plan finding costs one markdown edit.
- **The review core rates each scope's risk itself, and every reply ends with its blind spots.** **Why:** human review belongs on risky changes and automation on the rest ([Osmani, 2026-10-26](https://x.com/addyosmani/status/2114604912520921136)). The model rates, so the loop never asks. The blind-spot line keeps "no findings" from reading as proof.
- **`/radin-review` prints the triage list once, and its question repeats none of it.** **Why:** the dialog text is cut short, and when it held the list the router dropped the printed copy.
- **A review sub-agent writes its report to a file and returns one line.** **Why:** the harness cuts a sub-agent's final message at about 4.9K characters, and four deep reviews lost their tail.
- **A plan is reviewed on two axes, Standards and Spec, and `/thermo-nuclear` runs only at session level.** **Why:** a missing criterion is one markdown edit before code exists. `/thermo-nuclear` was a third of each planning dispatch, and a plan has no code to judge. Plan findings stay in the plan, because an entry about unwritten code comes back as work.
- **Planning is just in time, and only for a flagged task.** **Why:** a plan of a later task describes a tree that earlier commits then change.
- **A flagged task plans inside its own execution leaf, through `/radin-plan` and its review, then implements from the plan in context.** **Why:** a separate planning leaf and execution leaf explored the same code from two cold starts. A plan cost about as much as an execution (238k against 163k tokens on average in one config dir). The plan file and its review stay as the pre-code gate and the record.
- **A plan-first leaf whose criterion measures time stops at `STATUS: PLANNED` with an `exclusive` clause, and `task-report` frees its claim.** **Why:** the router learns only from the plan that the task must run alone, so the code waits for a solo dispatch.
- **The plan-first prompt names the unmerged lane branch of a done dependency, read-only.** **Why:** a leaf reads main, so work on another lane's branch looked absent and blocked the plan until the merge. Only a branch name reaches the prompt, never the lane mode.
- **Whether a task needs a plan is decided at record time, with no confirmation gate.** **Why:** a gate stalled the capture, and the reply reports every verdict for correction.
- **`radin-record` sizes an entry to be worth a leaf, and appends an item to the unplanned entry that changes the same code.** **Why:** a leaf costs 2 to 4M input tokens and 30 to 50 turns whatever its diff size; a 1-line fix took 2.9M. Entries that fixed code the same batch had just written paid planning and review twice. Append only, so a wrong join drops nothing.
- **`radin-record` picks the decision channel per item, after the fact lookups.** **Why:** a count of decisions cannot tell a vague prompt from a clear one, and a fact the agent checks first is a question the user never answers.
- **`radin-record` settles every Decision before it logs, reads the code each item will change for choices the entry text hides, and never accepts "later".** Only a sub-agent run, with no user to ask, writes `**Open decision:**`. **Why:** the user kept settling open decisions at batch end by hand. A deferral at record time costs a stalled or parked task later.
- **Every execution task runs on the major model, whatever its complexity.** **Why:** a haiku leaf tuning constants from device runs failed for hours, one returned no `STATUS:` line, and another needed a debug pass. The minor model serves only fact-finding.
- **`radin-batch` and `radin-do` share one loop body.** **Why:** a change to the loop is a one-file edit, and the two cannot drift.
- **Execution concurrency is one lane per track, up to a cap, one task at a time per lane.** A track is one group of an epic's open tasks linked by dependencies inside the epic, so an epic of independent chains runs as several lanes (`world-render.1`, `world-render.2`). Tracks of one epic skip the overlap check. Debug and fact-finding dispatches run in parallel. **Why:** parallel agents in one checkout corrupt each other's commits. Dispatches that write no repo code cannot collide. One lane per epic ran a 14-task epic one task at a time. Only a dependency orders two tasks: git merges the files both touch, and the merge leaf resolves a conflict.
- **A track whose open tasks fall into several dependency groups moves each group to a new track at its next `task-next --lane`.** The old track then has no task, so it merges first. **Why:** union-find put 11 floors that shared one done dependency on a single track, and they ran one at a time for 12 hours.
- **A listed task order is the rank, not a hold. Only an ask for one task at a time turns the parallel switch off.** **Why:** a router read "in this order" as strict and left three lane slots empty for 12 hours.
- **The lane mode is derived once per run and stays fixed.** **Why:** a merge into main while a leaf edits the main checkout corrupts that leaf, so worktrees must exist from the start. A lane's next task builds on the previous one, so a lane task is done at its lane commit, not at the merge.
- **A lane syncs with the base before each task, and commits an unrecovered task's work on the lane, which lands it on the base.** **Why:** a leaf cannot dispatch the merge agent, so `state step` syncs. Ancestry stays right after a restart, where a hash marker goes stale. Work parked on a `radin/wip` branch stayed off main, and the user had to land it by hand so other agents could start from it.
- **A track forks from, syncs from and merges into the base like any lane, with its own gate.** **Why:** an epic integration branch merged only after its last track, and a track that held only blocked tasks never finished, so the whole epic stayed off main.
- **A lane merges into the base after each task, one lane at a time, first done first merged, as a fast-forward.** A lane with a ready task keeps its worktree and runs on after its gate. The lane rebases onto the base first, and `completed.json` follows each moved commit hash. A merge commit exists only where the rebase conflicts, and its subject is `chore(lanes): ...`. **Why:** every task commit stays on the base history, the log stays linear, and the log holds no `merge main into` commits. Merging after each task lets every other lane sync with it at once. Syncing first moves every conflict into the lane worktree, so the user's checkout never holds a conflicted merge.
- **A merged lane passes the gate on main, and a red main files a fix and never reverts.** The lane gate runs only the checks that the merged files reach, and the session gate runs the full suite. Only a red that passes at the base before the merge counts. Two failed attempts file a top-priority fix that runs as its own lane ahead of every other merge. A fix lane that fails twice files a plain fix task and frees the queue. **Why:** lane leaves test only what their diff reaches, so the merge order is checked once on main. One batch ran the full check 117 times, over 5 h of a merge queue that moves one lane at a time. Never reverting keeps the work, and fixing main outranks other work. A red that predates the lane filed a fix lane that could not turn green, and that fix lane asked the user.
- **The session gate runs once per batch and files each red it cannot fix as a task the same batch runs.** A red that needs a product choice takes the option closest to the backlog's intent. **Why:** the next batch starts from a fixed main and never fixes reds it did not cause. A second gate would loop on a red no task can fix.
- **A merge or sync agent keeps the newer side of a product conflict and names it in `chose:`.** **Why:** merge questions sent to the user stalled the run, and the newer task is closer to the backlog's current intent.
- **The run start recovers lanes before it lands legacy branches.** **Why:** a surviving lane marker means a task started and neither finished nor parked, so its work is committed on the lane first.
- **A task with a timing or performance criterion runs alone.** **Why:** parallel agents held the machine load near 5, so a 16.6 ms frame criterion read 235 to 507 ms and the base failed too.
- **`reconcile` lands every leftover `radin/*` branch whatever its task's status, `radin/wip/*` included, and files a follow-up for unfinished work.** A conflict goes to one merge leaf. **Why:** one repo held 21 unmerged branches after their tasks left the backlog. A follow-up keeps the unfinished part on the backlog, at the cost of incomplete work on the base. A squash keeps bisect off half-built states.
- **`reconcile`, the report and `prepare` commit a dirty tree instead of stashing it, and never into a running task's worktree.** **Why:** a stash hid the user's own edits, where a commit blocks nothing, loses nothing and undoes with `git reset --soft HEAD~`. The report once committed a running leaf's work.
- **`state leftovers` scans git and the journal repo-wide and only reports.** **Why:** a session-scoped list never saw a branch from a crashed session.
- **The lane cap is set per machine at install and defaults to 2. "Off" stores 1. A repo cap (`state lane-cap <n>`, the TUI palette) overrides it.** **Why:** repos differ in how many builds and tests one machine can run at once. The cap bounds planning too: a 99-task backlog once sent every ready task to planning at once.
- **A lane claims only its own pending tasks.** **Why:** the global lowest order can belong to a waiting epic and run in the wrong tree.
- **The CLI records each overlap decision with its evidence.** **Why:** the router never holds the evidence, and a hand-written record drops on a typo.
- **`reconcile` first settles each recorded branch that is gone, from its landing and conflict marks.** **Why:** a task landed by hand or by the merge leaf under another hash stayed "merge pending" forever. `git cherry` misses a squash of several commits.
- **The startup leftovers check reads refs and mark files, with no pipe.** **Why:** a pipe under `pipefail` failed whenever `grep` exited early, so 25 unmerged branches printed no line.
- **A radin stash is judged against every open task and applied, never popped, into that task's tree.** **Why:** the stash message names the task about to start, not the owner of the work, and `pop` loses the only copy on a conflict.
- **A leaf records its own base's red tests, and `prepare` runs no test.** **Why:** each task has its own base, and the CLI holds no test command. **Accepted cost:** a red base test the diff never reaches goes unrecorded.
- **A task's lane, branch and worktree are derived at call time, never recorded.** The one record is `tracks`, written by `lanes-init`, and it applies only while the task stays in its epic. A task that joins a split epic later takes a new track. **Why:** a recorded value goes stale when the task's epic changes. A track derived at call time would rename a running lane when a task added mid-run links two tracks.
- **`steps-init` deletes the legacy marker paths after the run start lands leftovers.** **Accepted cost:** a legacy finished task whose branch was deleted by hand reruns.
- **`radin state step` runs the lane loop's deterministic verbs, and the router only dispatches and records.** One call per round prints the sub-agent work. **Why:** the routing was 130 lines of prose a model could misorder, and no test drove the whole loop. `tests/run_loop.rs` now plays a batch with scripted leaves.
- **The lane loop ends with no teardown.** **Why:** Phase 4.5 files fix entries and returns to the loop, and a teardown made `task-next` pick none of them.

## The human TUI

- **It draws and dispatches keys, nothing else.** Every read and write goes through `backlog` or `state`. A key that needs a missing operation means a new verb.
- **It is ratatui over crossterm.** **Why:** the old C TUI hand-rolled what ratatui and `unicode-width` own, and the tests drive it through a pty.
- **A frame goes out in one write inside synchronized output, and a fresh terminal repaints after `$EDITOR` or `$PAGER`.** **Why:** a partial frame flickers, and an outside program drew outside the buffer.
- **The lanes view uses its own verb, not the router's.** **Why:** the router parses its own columns, and the TUI parses no `.radin/` file.
- **The first CLI run in a repo migrates legacy state into `.radin`, copy first, delete last.** **Why:** `install.sh` cannot see consumer repos, and copying first leaves both sources whole after a crash. A backup copy would sit untracked in the user's repo for good.
- **The run that creates `.radin` ignores it in git, once.** **Why:** the default is an untracked backlog, and a user who deletes the line keeps it tracked with no marker file.
- **The tree is in creation order, and only four keys reorder it, for one session.** **Why:** a reload must move no row under the cursor. k9s is the reference for later keybindings.
- **One action table drives keys, footer, help and palette.** **Why:** a key added in one place and missing from help was the old drift.
- **`/` filters the rows as typed, and `^p` opens the palette.** A filter expands every epic that holds a match. **Why:** a marked full list still had to be scanned by eye. `^p` and `^n` are the palette keys of editors, so they also move in the palette, a picker and the `/` prompt.
- **`o` pages the run order verbatim.** **Why:** priority sort is not the order `radin-batch` runs, and a human can create that conflict with nothing on screen to show it.
- **A list row shows only the two sort keys, and the pane shows the rest.** There is no focus concept.
- **The pane renders a Markdown subset and wraps by display column at build time.** **Why:** one buffer entry is one screen line, so scrolling needs no map.
- **Under 100 columns the pane is not drawn.** **Why:** people read this on a phone.
- **An idle TUI polls the index's mtime and size.** **Why:** an agent in another terminal writes the same index. Seconds and size avoid a platform branch for nanoseconds.
- **`p` writes the parallel switch through the CLI, and the batch reads it once at start.** **Why:** one owner for the switch, and a toggle never splits a run. An unset switch counts as yes.
- **`NO_COLOR` keeps attributes and drops colors, and priority colors use an absolute map.** **Why:** no other task's number moves a row's color, and every other color is structural.
- **It is not a skill, and no agent invokes it.** Off a terminal it prints usage and exits non-zero. **Why:** a skill or pipe trapped in a full-screen app would hang until a timeout.

## Decisions that look like bugs

The router's per-task verification and just-in-time planning are in [the run loop](#the-run-loop).

- **What a sub-agent learns stays on its task.** It records a `**Fact:**` or `**Root cause:**` line, and the long form goes in `state/facts/<id>.md`. **Why:** a shared note file is cross-task memory, and a leaf must start cold.
- **`radin-batch` lane mode never reaches a prompt.** Only `radin state lanes-init` and `radin state prepare` turn it into git commands. **Why:** a model that receives a tree name can eventually override the mode.
- **A task's lane, branch and worktree are derived, not recorded.** `task_lane`, `task_branch` and `task_worktree` read the lane mode and the task's epic at call time. **Why:** no `prepared/` file exists to go stale.
- **The TUI `p` key is the parallel switch, and priority is palette-only.** **Why:** `ACTIONS` allows one action per key, and the epic assigns `p` to the switch.
- **`radin wire` snapshots before the upstream write.** **Why:** the upstream installer replaces the whole hook array and does not merge ([limits](#limits-of-the-codebase-memory-mcp-bracket)).
- **`order` moves a dependency up, never a dependent down.** **Why:** Kahn's algorithm with a priority tie-break discards more of the human ranking.
- **The TUI task list is a dependency tree: execution number, tree guide, title, then `← n` for the other tasks it waits on.** A task hangs under the dependency that runs last among those in its epic. An epic header names the epics it runs after. A glyph shows only a running, failed or blocked task. Type, priority, plan state and age stay in the detail pane. The `←` column goes below 40 inner columns. **Why:** radin is a software factory. The human reads the backlog, its run order and its links, and priority and planning are inputs to the agent.
- **`COLORTERM=truecolor` or `24bit` selects the GitHub dark (Primer `dark_default`) palette.** Other 256-colour and 16-colour terminals keep their palettes. **Why:** the owner's terminal and editor use that theme, and 24-bit colour is the only way to match it exactly.
- **The detail pane opens with the title and one chip line, and holds only the fields the chip line lacks.** A leading `**Label:**` in a body paints in the key colour, and prose wraps at 92 columns. **Why:** the old pane spent ten lines on category, priority and dates before the body, and bold labels such as `**Decision:**` vanished into plain text.
- **The TUI lists an epic with no task after every epic that holds one, dimmed, headed `(empty)`.** **Why:** `epic-remove` and the description editor act on a selected header, so hiding it breaks them, and a `(0)` header in name order read as a bug in a backlog with leftover epics.
- **The TUI sorts by execution order (`backlog order --steps`) at start, and epics by their first task's place.** `Shift-A` (creation order, which no mutation moves), `Shift-P`, `Shift-C`, `Shift-T` and `Shift-O` switch the sort for one session, and the header shows it. **Why:** the human wants to see the order the factory runs. A priority or dependency edit moves a row because it changes that order. The CLI `list` default stays `priority`, the contract `radin-prioritization.md` reads.
- **One sub-agent takes one task and returns one `STATUS` line.** **Why:** a leaf starts cold, so batching tasks for file locality saves no tokens.
- **No arena or judge at execution level.** At planning it stays an opt-in in its own backlog entry, gated on a review-origin rollup. **Why:** N worktrees and a judge that reads N diffs break the router's low-resolution rule.
- **No model escalation on retry.** All four roles (planning, execution, review, debug) default to sonnet.
