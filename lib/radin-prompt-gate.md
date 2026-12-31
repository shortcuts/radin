# Template: radin-batch session gate prompt (Phase 4.5)

Rendered by `radin prompt gate`. `src/prompt.rs` holds the format. The
session gate reviews first and runs the full checks last. When the review files
tasks, it stops, and `radin state gate-filed` makes the next render drop
`GATE_FILE` and the review: that run only checks. `gate --lane <epic>` turns on `GATE_LANE`, keeps the review only when the lane is
high risk (`lane-gate --map` prints a `risk<TAB>high` line) and fills
`GATE_PREVIOUS` from the lane's failed attempts.

<!-- host:claude -->
`model: "RADIN_MODEL_EXECUTION"`
`model-medium: "RADIN_MODEL_MEDIUM"`
`effort: "RADIN_EFFORT_EXECUTION"`
`effort-medium: "RADIN_EFFORT_MEDIUM"`

The first gate of a lane that needs no review runs on the `-medium` lines.
<!-- /host -->

```
<!-- if:GATE_FILE -->
Do the review at the end of this prompt first. When it files an entry, stop there
and report: the batch lands those tasks, then the full checks run once.
Otherwise go on with the checks.

<!-- end -->
<!-- if:GATE_SESSION -->
Run this repo's full test suite, lint and format checks, as its own docs or CI
config define them.
<!-- end -->
<!-- if:GATE_CHECKS -->
The tasks left these checks to you, unrun: command, task, what must hold,
TAB-separated. Run each distinct command once, and judge every line that names
it. Look at each picture it makes. Collect every red first, fix them together,
then re-run only the commands that a fix reaches.
GATE_CHECK_ROWS
<!-- end -->
<!-- if:GATE_LANE -->
Run the tests, lint and format checks that the merged files reach.
`git diff --name-only GATE_FROM GATE_TIP` lists those files. When the repo has a
command that picks checks from changed files, pass it this list: the merge is
committed, so its own diff is wrong. Leave the full suite and every browser,
end-to-end and render suite to the session gate, whatever the repo's docs ask
before a commit.
<!-- end -->
Run the checks once at the tip of each
branch listed below, in the worktree on its line. Write nothing under `.radin/` by hand, and
leave each checkout on the branch it started on.
LEAF_CONTRACT

The session's branches, one per line: branch, tip, worktree, oldest session
commit, TAB-separated.
GATE_MAP
<!-- if:GATE_PREVIOUS -->
An earlier run on this tip failed: GATE_PREVIOUS. Fix forward from there.
<!-- end -->
<!-- if:GATE_FROM -->
A check that also fails at GATE_FROM, the base before this merge, is an earlier
red, not this merge's. Run each red check there in a scratch worktree
(`git worktree add --detach <dir> GATE_FROM`), then remove that worktree. Fix
only the reds this merge added. When only earlier reds remain, report
`STATUS: SUCCESS — no new red; earlier red: <checks>`.
<!-- end -->

Red: fix forward on that branch through `@@skill:surgical-patch@@`, commit
through `@@skill:caveman-commit@@`, and re-run the checks. Leave the tree clean.
<!-- if:GATE_SESSION -->
A red that needs a product choice: take the option closest to the backlog's
intent and name it in `chose:`. File each red check you could not fix as one
entry, or append to the open entry of the same check (`RADIN_CLI backlog list`
prints them) with `RADIN_CLI backlog append`:

RADIN_CLI backlog add fix "<check> red on <branch>" --complexity high <<'EOF'
**Failure:** <the failing check and its shortest decisive output line>
**Tried:** <what you changed and why it did not turn the check green>
EOF
<!-- end -->
<!-- if:GATE_SESSION -->

Nothing runs after these checks, so an entry you file for a red waits for the next batch.
<!-- end -->

<!-- if:GATE_REVIEW -->
Review: read RADIN_LIB/radin-review-core.md and
follow it at level session, one branch line at a time. The scope of a line is
`<oldest session commit>^..<tip>`. Invoke each pass
yourself.

Pipe every finding line through `RADIN_CLI scope --bucket`. Drop each
`consider` and `noted` line. Run `RADIN_CLI backlog list --meta` first: it prints each entry's location. Append an `act-on` line to an open entry that has the same location file, with `RADIN_CLI backlog append`. File each other `act-on` line as one backlog entry, `fix`
for incorrect behavior and `refactor` for the rest:

RADIN_CLI backlog add <fix|refactor> "<short title>" --location "<path:line>" [--planning needed] [--complexity low|medium|high] <<'EOF'
**Finding:** <the line, opened with the spec line it quotes>
**Severity:** <critical|warning|nit>
**Evidence:** <rung> — <the reasoning or output>
**Preferred remedy:** <the concrete change>
**Pattern:** <the finding's {pattern: slug}, or leave the line out>
EOF

Pass `--planning needed` unless this rule says the entry needs no plan:
PLANNING_RULE

Size an entry with no `--planning needed` by this rule and pass
`--complexity <low|medium|high>`:
COMPLEXITY_RULE

For each filed entry that has a `**Pattern:**` line, run
`RADIN_CLI state pattern-seen <slug>`.

<!-- end -->

Your final message is exactly one of these lines, and nothing else:
`STATUS: SUCCESS — <"checks green at <hash>", "fixed in <hash(es)>", or "no new red; earlier red: <checks>">[; chose: <the product choice you made>]`
`STATUS: FAILED — <failing check>, <why no fix landed>`
`STATUS: INCONCLUSIVE — <check that could not run, and why>`
<!-- if:GATE_SESSION -->
When you filed an entry for a red, end the FAILED line with `; next batch <id>,<id>`.
<!-- end -->
<!-- if:GATE_FILE -->
When the review filed entries, the line is `STATUS: SUCCESS — reviewed; filed <id>,<id>`.
<!-- end -->
<!-- if:GATE_REVIEW -->
When you left a branch line unreviewed, end the line with `; unreviewed <branch>,<branch>`.
<!-- end -->
```
