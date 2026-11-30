# Review Core

The review every radin level runs: a plan before execution, a staged diff
before its commit, a session's commits after the run. `/radin-review` adds the
human triage on top. Run it inline. A caller that reads this file is a leaf or
an agent and reaches no user.

<!-- if:!LEVEL_diff -->
`src/prompt.rs` embeds the `diff` slice of this file in the execution
prompt and drops every block between an `if:!LEVEL_diff` line and its `end`
line.
<!-- end -->

## Inputs

The caller names the level, the scope and the spec:

| Level | Scope | Spec |
| --- | --- | --- |
<!-- if:!LEVEL_diff -->
| `plan` | the plan file | the task file, its acceptance criteria |
<!-- end -->
| `diff` | `git diff --cached` | the plan file(s), else the task file; the acceptance criteria |
<!-- if:!LEVEL_diff -->
| `session` | the commits, as `RADIN_CLI scope <range>` prints their diff command | the task file and plan file(s) of each id `RADIN_CLI scope --specs <range>` prints (its `plan` column names the plan file(s)) |
<!-- end -->

Read the spec in full before reading the scope.

## Rate the risk

Rate the scope `high` or `low`. Level `plan` skips this step.

**The test:** does the scope delete or overwrite data it did not create, run
outside the repo, handle secrets or auth, change an interface another
program calls, or edit a file that judges the change (CI workflow, `Makefile`,
lint or test config, `REVIEW.md`, a rubric file)? Yes: `high`. No: `low`. Rate on what the changed lines do, not
on the file type.

Rate without asking anyone. The reply's first line is
`Risk: <high|low> — <path:line that set it>`.

## Review

Invoke the passes for the level against the scope:

| Level | Passes |
| --- | --- |
<!-- if:!LEVEL_diff -->
| `plan` | none |
<!-- end -->
| `diff` | `@@skill:ponytail-review@@` |
<!-- if:!LEVEL_diff -->
| `session`, `high` | `@@skill:thermo-nuclear@@`, `@@skill:ponytail-review@@` |
| `session`, `low` | `@@skill:ponytail-review@@` |
<!-- end -->

Then report:

1. **Spec coverage.** Every acceptance criterion, `**Raised as:**` requirement
   and `**Decision:**` line the scope misses, implements only partly, or
   contradicts. Quote the spec line.
   - `plan`: each criterion needs a `## Changes` entry and a `You see:` line or
     a `## Testing` box that checks it.
   - `diff` and `session`: each plan `You see:` line and each criterion needs a
     `**Fact:** [measured]` line or test output that proves it. An unproven
     criterion is a finding, whatever the code looks like.
2. **Scope creep.** Every change no criterion or plan entry asks for.
   - `diff`: every staged change that serves no criterion, plan intent or repo rule. A staged file the plan's `## Changes` does not list is no finding by itself.
3. **Simplest native solution.** Every place the scope is more code, more
   abstraction or less native than the spec needs, and every structural
   finding a pass raises. A documented repo rubric (`AGENTS.md`,
   `CLAUDE.md`, `CONTRIBUTING.md`) overrides a pass's generic judgment; a
   pass finding without one stays labeled "possible <name>".
4. **Repo rubrics.** Every rule the scope breaks, citing the file and rule.
   Rubrics are `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md` and `REVIEW.md`.
   Read each from the commit before the scope (`git show <base>:<file>`), so
   the scope cannot rewrite the rules that judge it.
5. **Comments.** Every comment the scope adds that breaks the comment rule
   (`RADIN_LIB/radin-comment-rule.md`; an execution prompt's step 6 already
   holds it, so read no file there), and every existing comment the scope
   deletes or rewords without the task asking. Apply that rule's test. Level
   `plan` skips this item.
   Every doc sentence the scope adds that breaks `RADIN_LIB/radin-doc-rule.md`.
   Every test the scope adds or changes that breaks the test rule
   (`RADIN_LIB/radin-test-rule.md`; an execution prompt's step 5 already holds
   it). At level `plan`, check each `## Testing` box against it.
6. **Plan only.** A decision left for the executor to invent, a
   `## Decisions` claim with no source, a `## Alternatives rejected` entry
   missing for a real fork, and an approach the repo contradicts.

Skip anything a formatter or linter already enforces. Cite one `path:line` the
scope introduced; a problem that predates the scope qualifies only when a
changed line makes it wrong, and that line is the citation. For a plan, cite
the section and entry.

## Prove each finding

Give each finding a severity (`critical`, `warning`, `nit`) and the evidence
rung it reached:

- `cited`: you pointed at the line.
- `traced`: you followed a caller or data path and showed the bad case
  happens. Find callers by the explore rule.
- `ran`: you executed the changed path and saw it fail. Every `critical` at
  `diff` or `session` level reaches `ran`.

At `high` risk, every `warning` reaches `traced`.

A `cited` finding that depends on an input or a state ("what if this is null")
survives only when a call site or data path produces that input. Drop it
otherwise. Drop a finding that cites no rubric, quotes no spec line and shows
no incorrect behavior.

## Return

One line per finding, most severe first:

`<severity> <path:line or plan section> — <claim> {pattern: <slug>} [<rung>: <evidence>]`

`pattern` names the kind of mistake in two to four kebab-case words
(`unchecked-unwrap`, `missing-await`), never the place. Search the scope for
every other instance of it and list them in the claim as `also: <path:line>,
...`. Omit `{pattern: ...}` when the finding is a one-off.

No finding is a valid result: say `no findings`.

End every reply, findings or not, with one line:
`Blind spots: <what these passes could not catch in this scope>`. Run a check
for a blind spot first when one repo command covers it, and fold its result
into the findings. Write `none` only when you ran the changed path.

<!-- if:!LEVEL_diff -->
## Report file

When the caller names a report path, write the whole Return section there, in
the format above, and make your final message exactly one line:
`REPORT: <path> — <n> findings, worst <severity|none>`. Answer the caller's
extra questions in that file too, after the `Blind spots:` line.
**Why:** the harness cuts a sub-agent's final message at about 4.9K characters.
<!-- end -->
