# Rule enforcers

One row per hard rule in [AGENTS.md](../../AGENTS.md). Add a row with every new hard rule.

| Rule | Enforcer | Gap |
| --- | --- | --- |
| Agents-host `SKILL.md` follows the Agent Skills spec | `tests/lints.rs` (`agents_render_of_every_skill_follows_the_agent_skills_spec`: fields, name, description length, body lines) | The spec's `skills-ref validate` is not run. |
| Rust style and lint | `make lint` and `make check` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `shellcheck` and `shfmt` on `install.sh`) | None. |
| `install.sh` is the only shell file and has no `uname` branch | `tests/lints.rs` shell lint (`*.sh` at the root, in `src/`, `lib/`, `skills/`, `hosts/`, `scripts/`) | A runtime OS branch written without `uname`; review only. |
| A skill description is a trigger | `tests/lints.rs` trigger lint (starts "Use for" or "Apply when") | Whether the trigger phrases match real asks; review only. |
| `~/.claude` ownership | `src/allow.rs` (`allow` keeps foreign rules, follows a symlink, `unallow` removes only radin's), `tests/install_*.rs` ("never overwrites a skill radin did not install", the agents companion skill cases), `SHIPPED` (install copies and uninstall removes only listed names) | Foreign content in the `CLAUDE.md` block is untested. |
| Migration of `~/.claude/.radin` aborts before any write | `tests/install_*.rs` (foreign `~/.radin`, failed `mv`, leftover staging directory, half-migrated, symlinked `~/.claude`, old updater) | An interrupted copy on a real second device is untested. |
| Rendered `.md` only under `~/.radin/hosts/<host>/lib` | `tests/install_*.rs` layout test, `tests/shipped.rs` (`lib` versus `hostlib` kinds) | None. |
| One list of shipped files | `tests/shipped.rs`, run by `make check` | README row text is hand-written. |
| The `fff` server entry is added only when absent and removed only when radin added it | `tests/install_companions.rs` (the claude fff test, the codex and opencode companion tests), `src/jsonedit.rs` (`opencode_mcp` keeps a foreign entry) | Codex `mcp get` exit codes run against a stub. |
| The comment hook entry is added once and removed alone | `src/hook.rs` (`wire_adds_one_entry_keeps_foreign_hooks_and_unwire_removes_only_it`), `tests/install_core.rs` three-host lifecycle, `tests/uninstall.rs` (`the_permissions_step_removes_radins_read_rules_only`) | A foreign hook placed inside radin's entry is removed with it. |
| codebase-memory-mcp goes only when radin recorded it or its binary is gone, with a copy of what is cut | `tests/install_core.rs` (`an_update_removes_the_code_graph_an_older_radin_installed`), `src/install/retired.rs` (section cut) | Upstream's real `uninstall` is stubbed. |
| `radin install` removes the stale `~/.radin/registry.json` | `tests/install_upgrade.rs` (`assert_migrated`) | Runs on the migration path only. |
| Install changes only paths radin owns | `tests/install_*.rs` (the unowned, edited and `--force` tests) | A foreign file inside a radin skill directory is overlaid, not checked. |
| A forbid hit stops one host | `tests/install_*.rs` (the claude and agents render-failure tests) | None. |
| Companion install is advisory | `tests/install_*.rs` ("a failing companion tool...") | None. |
| One owner per delegation | `tests/lints.rs` (every name resolves) | Nothing for "one file per delegation"; review only. |
| One owner per prose rule | `LEAF_CONTRACT`, `EXPLORE_RULE`, `OPEN_DECISIONS_RULE` and `PLANNING_RULE` tokens, `tests/lints.rs` (new verbatim sentence copy) | A paraphrase or contradiction; review only. |
| Name each companion directly, no guard or escape clause | `tests/lints.rs` guard phrases | A paraphrase escapes the phrase list. |
| A test must be able to fail | `tests/lints.rs` bare `! cmd` lint | Other vacuous patterns; review only. |
| Tests never touch the real device setup | `make test` runs `cargo test` with `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `XDG_CONFIG_HOME` and `OPENCODE_CONFIG` unset and fails when `make real-setup-sum` differs before and after; `tests/common/mod.rs` `isolate` points every host path under a temp `HOME` | A test that reads the keychain or another real path; review only. |
| `RADIN_HOST` selects skill names, never a state dir | `src/host.rs` unit tests | None. |
| Legacy `.claude/.radin` and `.agents/.radin` migrate into `.radin` without loss | `tests/migrate.rs` | A crash between the copy and the rename is untested. |
| `.gitignore` gets `.radin/` once | `tests/migrate.rs` | None. |
| Git sees no run file under `.radin/state/` | `tests/migrate.rs` | A file that git already tracks stays tracked. |
| A tracked `.radin/` is committed when its task lands | `tests/state_lanes.rs` (both `a_tracked_backlog` tests) | A commit that git refuses only warns. |
| `radin doctor` checks every installed host | `tests/doctor.rs` | The real CLI probes (Codex `/hooks`, opencode version) run against stubs. |
| `radin uninstall` removes only bytes radin still owns | `tests/uninstall.rs`, the three-host lifecycle test in `tests/install_*.rs` | Foreign text inside a radin block is stripped with it. |
| The agents render names no Claude-only tool and holds no model line | `lib/forbid-agents.txt`, `tests/lints.rs` forbid lint, `src/render.rs` unit tests | A paraphrase of a tool name; review only. |
| Every host path variable is isolated | `tests/isolation.rs` (both tests) | None. |
| A three-host lifecycle leaves no radin file | The three-host lifecycle test in `tests/install_*.rs` | The real CLIs are not run; `make verify-hosts` owns that. |
| Real CLIs load radin's files | `make verify-hosts` (opt-in) and `tests/verify_hosts.rs` (`a_complete_tree_passes_both_hosts` runs against stubs in `make test`) | Linux and opencode 1.x unverified; opencode skills are a file check only. |
| `--dry-run` changes nothing | `tests/install_*.rs` ("--dry-run lists the writes the real run makes and changes nothing") | Companion command text is printed, not run. |
| Install asks every question before the first write | `tests/install_*.rs` wizard cases (forward, back, checkbox, `--update` Recap, `--yes` and `STEP_TOTAL`) | A terminal that rejects raw mode falls back to numbered prompts with no back; review only. |
| A selected host with no CLI still installs | `tests/install_*.rs` ("every selected host installs its files when no host CLI exists") | None. |
| `radin update` keeps a failed host in the manifest | `tests/install_*.rs` ("--update leaves a host whose render fails untouched...") | None. |
| `lane-next` holds a lane beside a running lane only on a file that open tasks of both name, shared docs aside, and records each decision as a `judged` line | `tests/state_lanes.rs` (`lane_next_holds_an_epic_whose_tasks_name_a_file_a_running_epic_names`, `lane_next_compares_the_open_tasks_*`) | A shared file no task names, or a shared function in separate files, still starts; the merge leaf resolves it. |
| An oversized task runs as parallel slices, and its closing task starts after every slice is on the base | `tests/run_loop.rs` (`a_split_task_on_the_main_checkout_*`, `slices_wait_until_the_commits_*`), `src/state/split.rs` and `src/state/lanes.rs` unit tests | Whether the leaf counts the files and splits; review only. |
| Lane mode is derived once per run; `main` mode makes no worktree and no branch | `tests/state_lanes.rs` | The router's overlap clearance is the run-loop task. |
| A lane merges only through the queue, as a fast-forward, one at a time | `tests/state_lanes.rs` queue and merge tests, `tests/prompt.rs` (`prompt_sync_lane_renders_the_epic_dir`), `tests/run_loop.rs` (`state step` drives the queue and a `merge-sync`) | None. |
| Lanes that are ready together share one gate, nothing merges while it runs, and a lane that waits holds no slot | `tests/run_loop.rs` (`lanes_that_finish_during_a_gate_*`, `a_lane_that_waits_for_its_gate_*`) | None. |
| A merged lane passes the gate before `lane-done`; a red main files a fix entry and never reverts | `tests/state_lanes.rs` (`lane_gate_*`, `two_failed_gates_*`, `an_open_hotfix_*`, `a_hotfix_lane_that_fails_twice_*`), `tests/prompt.rs` (`prompt_gate_lane_renders_*`), `tests/run_loop.rs` (a retried gate) | A red gate's hotfix lane runs in no whole-loop test. |
| A dead lane session is recovered in Phase 0 without landing unverified work | `tests/state_lanes.rs` (`lanes_recover_*`, `recover_keeps_a_lane_task_on_its_lane_*`, `prepare_resumes_a_parked_task_in_main_mode`) | A crash in the root checkout mid-merge is untested. |
| Legacy task state is gone: `reconcile` lands a legacy branch without markers and `steps-init` clears them | `tests/state_1.rs`, `tests/state_2.rs` | A crash between the squash and the record is untested. |
| A parked lane task keeps its work on its lane | `tests/state_lanes.rs` park tests | The `claim` MAX_ATTEMPTS path is untested. |
| A task commit cannot quietly edit the files that judge it | `tests/state_1.rs` (`task_report_journals_a_verification_file_edit_*`, `a_verification_file_the_plan_lists_*`), `src/state/plan_cover.rs` unit test | The path list is fixed, not per repo; a repo-specific check file is unlisted. |
| A high-risk lane gets a fresh-context review | `tests/state_lanes.rs` (`a_lane_map_prints_risk_high_*`), `tests/prompt.rs` (`prompt_gate_lane_reviews_a_high_risk_lane`) | The leaf's own `risk=` rating by `lib/radin-risk-rule.md` feeds the trailer; a wrong rating is review only. |
| A repeated finding pattern becomes a backlog entry for a mechanical check | `tests/state_1.rs` (`pattern_seen_counts_per_slug_*`) | Whether the leaf that works the entry writes a check or falls back to `REVIEW.md`; review only. |
| Context a host loads stays under a ceiling | `radin context --check` in `make check` (`ALWAYS_CEILING` and `ROUTE_CEILING` in `src/context.rs`), `tests/context.rs` | The 4-bytes-a-token estimate is rough; `radin stats` shows the measured load. A new `RADIN_LIB/` reference in a lib file raises a route, so a ceiling bump needs a reason in the commit. |
| Same checks locally and in CI | `make check` and `make test` in `.github/workflows/ci.yml` | Linux run unverified. |
| Deterministic work lives in the CLI | `tests/lints.rs` raw `git` lint over `lib/radin-run.md` and `lib/radin-batch-*.md` | Other deterministic steps in prose, and a raw `git` outside those files; review only. |
| No namespaced companion name outside the table | `tests/lints.rs` name lint (tokens missing from a table) and its skill-name tests | A bare name written without a slash; review only. |
| Host-specific text lives in host blocks | `src/render.rs` (marker errors, surviving forbidden string) and the `tests/lints.rs` forbid lint with `hosts/forbid-baseline.txt` | A Claude-only idea worded with no forbidden string; review only. |
| Agent docs cite only tests and files that exist | `tests/lints.rs` (`doc_reference_to_a_missing_test_or_file_fails`, over `AGENTS.md`, `DECISIONS.md` and this table) | A test name with fewer than four underscores and no `*`, and a path outside `src/` and `tests/`, go unchecked. |
| `src/` writes JSON with `serde_json` | `tests/lints.rs` (`json_built_by_format_fails`) | A substring read of a JSON line; `src/stats` reads transcripts that way on purpose, for speed. |
| The lane loop's routing is a CLI verb that runs beside working agents, starts none twice and loses no gate | `tests/run_loop.rs` plays batches with scripted leaves through `state step` and pins the trace (`step_after_each_agent_*`, `a_wip_commit_before_the_merge_of_a_queued_lane_keeps_its_gate`, `a_task_in_its_debug_or_fact_pass_*`) | The router's recording of each result is prose; review only. |
| A lane merge leaves unrelated uncommitted files of the main checkout alone | `tests/run_loop.rs` (`step_after_each_agent_*`, `a_foreign_edit_that_conflicts_with_the_lane_goes_to_the_sync_agent`) | A file edited between the check and the merge makes git refuse; the next `step` retries. |
| A check that several tasks share runs once, at the session gate | `tests/run_loop.rs` (`a_check_two_tasks_hand_over_reaches_the_session_gate_once_they_land`) and `tests/prompt.rs` (`a_leaf_hands_shared_checks_over_only_when_the_run_has_other_work`, `the_session_gate_prompt_lists_the_handed_checks`) | Whether a leaf leaves a costly check; review only. |
| Lifecycle diagrams match the skills and the run loop | None; `make diagrams` regenerates the SVGs | Review only. |
| Claude render unchanged | `tests/golden_render.rs` and `tests/install_core.rs`, `make golden` | Files outside `SKILL.md` and `lib/*.md` are unhashed. |
