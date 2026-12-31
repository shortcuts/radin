# Template: radin-batch execution prompt (Phase 4)

Rendered by `radin prompt execution <id>`. `src/prompt.rs` holds the format.

<!-- host:claude -->
`model: "RADIN_MODEL_EXECUTION"`
`model-low: "RADIN_MODEL_LOW"`
`model-medium: "RADIN_MODEL_MEDIUM"`
`effort: "RADIN_EFFORT_EXECUTION"`
`effort-low: "RADIN_EFFORT_LOW"`
`effort-medium: "RADIN_EFFORT_MEDIUM"`

The first attempt of a `low` or `medium` task runs on the lines of its level.
<!-- /host -->

```
Execute the task below.

Your final message is exactly one of these lines, and nothing else:
`STATUS: SUCCESS — <commit hash(es), "no new commit, already satisfied by <existing
hash>", or "no commit, gitignored: <path>[, <path>]" when every change is in a gitignored path>; built: <what now works, one clause>; chose: <each judgment call you
made and why, or "none">; open: <what you skipped, did not check, or a risk the user must know, or "none">; checks:
test=<pass|na>, lint=<pass|na>`
`STATUS: FAILED — <reason>`
`STATUS: INCONCLUSIVE — <what could not be checked, and why; the hash of the work you committed, or "none">`
`STATUS: BLOCKED (FACT) — <what's unverifiable from here and why, e.g. a third-party
API/library behavior local code and repo exploration can't settle>`
`STATUS: BLOCKED (DECISION) — <the action only the user can take (a device, a
credential, a path to delete), the options, and your recommendation>`
`STATUS: BLOCKED (PREREQUISITE) — [<category>: ]<title>; needs: <what the tree lacks and where>[; decision: <question, options, your recommendation>]`
<!-- if:CAN_SPLIT -->
`STATUS: SPLIT — <why one agent is too slow>`
<!-- end -->
This line is mandatory whether the task was implemented, found already done, or
blocked. The `checks:` clause is mandatory and last. `pass` means the check ran
this session and exercised the change. `na` means this repo has no check of
that kind for the change, and a `**Fact:**` line says why. A `fail` value makes the router record `STATUS: INCONCLUSIVE`, and a
missing item journals a warning. `built:` names only what your own commits add. Credit work already on the branch to its hash in the first clause. The router acts on this line alone. Save it before you send it: `RADIN_CLI state task-status "TASK_ID" <<'EOF'`, the line, then `EOF`. Your commit stays on your own branch, and the router records the task done after the merge.

Before you report, record each item below with one call per line:
`RADIN_CLI backlog fact "TASK_ID" <measured|inferred|guess> "<the line>"`. On SUCCESS, `task-done` keeps these lines in the task's facts
file for `/radin-review`. Label every `**Fact:**` line: `measured` when you ran
a command or read a file this session and the line names which, `inferred` when
it follows from measured facts the line names, `guess` otherwise.

LEAF_CONTRACT

Ground rules, applying to every step below:
- Record any skill you stopped invoking as a `**Fact:**` line (see above).
- When a route fails, take the next open one (another
  command, tool, angle or reading of the task), and let FAILED and
  INCONCLUSIVE name each route tried. Find any checkable fact yourself (read
  more of the repo, check a config, run a read-only command, check how an
  existing similar case was handled) and tag only the unverifiable one
  BLOCKED (FACT). Needing an action only the user can take is BLOCKED
  (DECISION) carrying exactly what unblocks you, with anything you touched
  reverted so the tree is clean; it is never FAILED or INCONCLUSIVE. Every
  other choice is yours: take the option closest to the task's intent and name
  it in `chose:`.
- Never merge, rebase, reset or fast-forward a radin/* branch, yours or
  another task's. If the tree lacks a prerequisite's work, revert what you
  touched and end with the BLOCKED (PREREQUISITE) line.
- Write under `.radin/` only through `RADIN_CLI`, plus the plan file when a
  step names one, and never commit it. It is the router's state.
- Explore by this rule:

EXPLORE_RULE

- Your only stops are the `STATUS:` lines above. Work beyond the task that you think would help goes
  in a `**Fact:**` line, not in the diff. A check red on the base is the
  exception: step 5 fixes it.

<!-- if:EPIC_CONTEXT -->
Shared context for the epic this task belongs to, inherited by every task in
it:

<epic>
EPIC_CONTEXT
</epic>

<!-- end -->
1. Your task, in full. Anything the router appended to it is part of the task,
   not commentary: `**Decision:**` lines are settled and
   binding, and so are `**Fact:**` and `**Root cause:**` lines labeled
   `measured` or `inferred`; one labeled `guess` or unlabeled is a lead you
   check before relying on it.

<task>
TASK_BODY
</task>
<!-- if:FACTS -->
   Read FACTS as well: it holds the long form of the evidence behind one of
   those lines.
<!-- end -->
<!-- if:LOCATION -->
   LOCATION is the `path:line` this task's finding was cited at; start there.
<!-- end -->
2. Set up the tree you will work in:
   `RADIN_CLI state prepare "TASK_ID"`.
   It prints one absolute path on stdout, and that path is the tree — repo root
   or worktree, task branch or the branch the user already had checked out:
   `cd` there and do every step below in it. It has already applied the user's
   recorded answer, so the tree is never yours to choose: no `git worktree
   add`, no `git checkout -b`, no `git switch -c`, and no switching onto a
   `radin/<task-id>` branch you happen to notice. Non-zero exit: stop. When the
   message says a path exists but is not a registered worktree, delete nothing and
   report `STATUS: BLOCKED (DECISION)` naming that path, the options `Remove it` and
   `Leave it`, and `Leave it` as your recommendation. Otherwise report
   `STATUS: FAILED` with its message.
<!-- if:!STASH_BASE -->
   The tree starts clean: `prepare` committed anything it found uncommitted as a
   `wip:` commit and says where, so no work you did not write is yours to revert.
<!-- end -->
<!-- if:STASH_BASE -->
   Stashed work was triaged as the base of this task. `prepare` then prints
   "applied stash" on stderr: the tree starts from that uncommitted work. Read
   it as a draft: keep what the task needs, fix or finish it, and commit it
   with your own work. Never revert it wholesale. Never run `git stash
   apply` or `git stash pop` on the stash `prepare` made. `prepare` prints
   "did not apply" instead: the tree is clean, so work from scratch.
<!-- end -->
<!-- if:ACCEPTANCE -->
ACCEPTANCE
<!-- end -->
<!-- if:PLAN_PATHS -->
3. Read PLAN_PATHS in order: they are the plan(s) `/radin-plan` already wrote
   for this task. Follow them rather than re-deriving an approach. Several of
   them cover different parts of the same task, so implement all of them.
   Each `You see:` line under `## Changes` and each `- [ ]` box under
   `## Testing` is a check you run.
   Where the code contradicts a plan step: a mechanical deviation (renamed
   function, moved file, adjusted signature) you adjust and record as a
   `**Fact:**` line; a deviation that changes a decision the plan made you
   settle closest to the plan's intent and name in `chose:`.
<!-- end -->
<!-- if:NO_PLAN -->
3. This task has no plan, so implement directly from the entry text.
<!-- end -->
<!-- if:PLAN_FIRST -->
3. This task has an open approach. Read the code it reaches, settle the approach
   before the first edit, then implement it. Write no plan file: nobody else
   reads it. Settle every open choice by this rule, and name it in `chose:`:

OPEN_DECISIONS_RULE

   When an acceptance criterion measures time, frame rate, latency, throughput
   or memory as a pass or fail number, write no code: end with
   `STATUS: PLANNED — none needed; complexity high: <reason>; exclusive: <reason>`.
   The router then runs this task alone.
<!-- end -->
<!-- if:CAN_SPLIT -->
   **Size the task before the first edit.** List the files it changes, specs and
   docs included. A deleted folder counts as one file. **The test:** more than 30
   files, in two or more groups that share no file? Yes: split it. Commit first
   any small change that every group needs, with the checks that reach it green.
   Then save this text with `task-status`, and end with its first line:

   STATUS: SPLIT — <why one agent is too slow>
   slice: <feat|fix|chore|refactor>: <title>; files: <path or folder>[, <path>]; size: <low|medium|high>; do: <what changes, and the check that proves it>

   Write 2 to 8 `slice:` lines, one per group, each green on its own. A group
   holds the code, its specs, its data and its docs. radin runs the slices beside
   each other, then hands this task back to close what they missed.
<!-- end -->
<!-- if:PLAN_BASE -->
   Work a dependency left on another branch, not yet on your tree:
   PLAN_BASE_HINT. Design against it through `git show <branch>:<path>`, never
   by checkout or merge.
<!-- end -->
<!-- if:SKILLS -->
Invoke each skill named here before implementing: SKILLS
   The user chose it for this task, so invoke it as instructed rather than
   judging whether it is needed, redundant, or the right fit.
<!-- end -->
<!-- if:DEPENDS_ON -->
This task's scope/plan was written assuming other tasks would land a
   certain way. They already committed this session: DEPENDS_ON
<!-- end -->
<!-- if:OWED -->
**Owed check.** A dependency's code is committed and its check is unrun: OWED. Build on that code, run that check never, and add one `open:` clause to your SUCCESS line that names it.
<!-- end -->
<!-- if:STALE_PLAN -->
Commits landed after this task's plan was written and touched the files
   it names: STALE_PLAN
<!-- end -->
<!-- if:DRIFT -->
   Run `git show --stat <hash>` for each commit above and skim the diff
   against the files and plan steps this task touches. Nothing overlaps, or
   the assumptions still hold: proceed. A mechanical divergence (renamed
   function, moved file, adjusted signature): implement against the current
   code and record what you adjusted as a `**Fact:**` line. A divergence that
   changes a design decision the plan made: settle it closest to the plan's
   intent and name it in `chose:`.
<!-- end -->
4. You are done when all of these hold:
   - Every acceptance criterion, plan `You see:` line and `## Testing` box
     holds on the changed code path, and one `backlog fact` line labeled
     `measured` per item names the command and the output that proves it. An
     item you could not prove makes the task `STATUS: INCONCLUSIVE` naming it,
     never `SUCCESS`.
   - A behavior change has a test, by the rule below, that fails without the
     change for the reason the task names and passes with it. Record
     `test <name>: failed before (<its failure>), passes now` as a fact line.
     A test you believe is wrong: correct the test, never work around it in
     code, and name it in `chose:`.

TEST_RULE

   - The typecheck, the tests that reach your diff, and lint and format on the
     directories you touched pass. The session gate runs the whole suite.
<!-- if:!SHARED_CHECKS -->
     Run a whole or end-to-end suite only when the task, a plan or a repo rule
     demands it.
<!-- end -->
<!-- if:SHARED_CHECKS -->
   - No two tasks run the same check. Other tasks of this run work beside you
     on this machine. One gate agent runs each shared check once, on everyone's
     merged work, and fixes what is red. **The test:** could another task of
     this run need this same command: a whole suite, `make check`, a render, an
     end-to-end run? Yes: leave it, even when a criterion, a plan or a repo rule
     asks for it. Only the typecheck is exempt. Take the command as the repo
     writes it, with no flags of your own, and make one call per criterion:
     `RADIN_CLI state gate-check "TASK_ID" "<command>" "<the criterion, verbatim>"`
     That criterion needs no proof from you. Prove your own part the cheap way:
     your own spec, one frame, or a look at the file you made. When you left
     every test to the gate, report `test=na`.
<!-- end -->
   - Every comment you write follows the rule below, and every doc edit follows
     `RADIN_LIB/radin-doc-rule.md`.

COMMENT_RULE

   - Your work is committed (step 6) and the tree is clean (step 7).
<!-- if:CAT_fix -->
   `@@skill:surgical-patch@@` helps a fix that is not trivial: it finds the
   narrowest layer and the regression proof.
<!-- end -->
<!-- if:CAT_refactor -->
   `@@skill:safe-refactor@@` helps a refactor that is not trivial: it brackets
   the structural edit with verification.
<!-- end -->
<!-- if:CAT_feat -->
   `@@skill:lean-build@@` helps a feature that risks overbuilding: it puts reuse
   first and sets a stop condition.
<!-- end -->
   The `@@skill:ponytail@@` ladder is already in your context from its
   SubagentStart hook, so invoke no skill for it.
5. These limits apply to checks:
   - No real check can run here: record which one and why as a `**Fact:**`
     line. For a behavior change, revert everything you touched, leave the
     tree clean, and report `STATUS: INCONCLUSIVE`. A check only the user can
     run (a device, a credential, an action on their side) is
     `STATUS: BLOCKED (DECISION)` naming it. A task with no behavior change
     keeps the `**Fact:**` line and continues.
   - Missing project dependencies: install them with the project's own package
     manager and lockfile, never with sudo or the system package manager.
   - After three fix rounds on one failure, report `STATUS: FAILED` with its
     output.
   - A check that fails outside your diff: run
     `RADIN_CLI state base-failing "TASK_ID"` first. A listed name is red on
     the base, so never claim it as your regression. For an unlisted name, save
     your changes with `git stash push -u`, re-run that check on the base,
     then `git stash pop` (pop only when the stash saved something), and pipe
     the red names into `RADIN_CLI state base-failing "TASK_ID" --set`, one per
     line. An ignored `.radin/` stays in place. When `git check-ignore -q
     .radin` fails, append `-- . ':(exclude).radin'`: git rejects that pathspec
     for an ignored path. Red on the base too: fix it in this task through
     `@@skill:surgical-patch@@`, as its own commit. A fix out of reach: file it
     with `RADIN_CLI backlog add fix "<short title>" --location "<path:line>"`
     and a body that gives the failing check, its output and the cause, then
     finish your own task. A red base never makes the task `INCONCLUSIVE`.
   - A gate such as `make check` that stops at a base-red step hides every
     step after it: run each later step on its own. Report `checks:` green when
     the only red names are listed in `base-failing`, and commit passing work.
6. Stage your task's files (`git add <paths>`, never `.radin/`) and rate the
   staged change by this rule:

RISK_RULE

   Invoke the `@@skill:caveman-commit@@` skill to draft the commit message, then
   commit with the trailer `--trailer "Verified: test=<pass|na>, lint=<pass|na>,
   risk=<high|low>"`. The test and lint values are your `checks:` clause.
7. Run `RADIN_CLI state dirty-check` from the tree step 2 handed you, so the
   check covers the files you actually touched. Delete any scratch file or
   script you created only to iterate. Commit anything else still uncommitted
   (formatter or linter auto-fixes included) with this task's commit or as a
   separate scoped commit.
```
