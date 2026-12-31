---
name: radin-record
description: |
  Use for /radin-record or any ask to save something for later, even a vague
  one ("add the findings"): scan the whole session. Logs bugs, follow-ups,
  ideas or feedback raised this session as backlog entries that outlive the
  conversation.
<!-- host:claude -->
argument-hint: "[what to log]"
<!-- /host -->
---
# Record to Backlog

## Step 1: Decide what to log

The instruction sets the scope:

- **Specific**: "add the auth timeout bug", "fix this issue", "work on adding that feature"
- **Generic**: "add the findings", "record everything", "we should probably": scan the whole
  session for anything a reasonable person calls a bug, follow-up, idea, or feedback.

One raised thing can be several sequential pieces of work ("add rate limiting on
top of new auth middleware" needs the middleware first). Log each piece as its
own entry, sized as a **vertical slice**:

- It cuts a narrow but complete path through every layer it touches.
- Landed, it is demoable or verifiable on its own.
- It fits one fresh context window.
- It is worth a leaf. A leaf pays the same planning, checks and review whatever
  its diff size, so a piece one function or one small diff covers joins the
  piece that touches the same module.
- A **prefactor**, the restructuring that makes the real change easy, is its
  own entry, which every entry needing it depends on, when it is a slice on its
  own. A small prefactor opens the entry that needs it.

**The test:** would two leaves read the same files, and could one commit carry
both? Yes: one entry. A piece that changes behavior another piece creates is
part of that piece's entry, never a dependent entry.

One change that fans across the codebase (a rename, a deletion) is the exception.
Log one entry per group of files that share nothing, tests and docs included, plus a
final entry that depends on every group and runs the full check.

An item too fuzzy to phrase as a sharp question is a **stub** ("figure out
caching at some point"): log one stub over the whole area, its body saying what
is unspecified and what is known, rather than pre-slicing it. Step 2
sharpens it later. A question you *can* state precisely is an ordinary entry,
blocked or not.

### An external ticket as context (optional)

A ticket key, Jira or GitHub issue URL: fetch it through its MCP,
and treat the ticket as extension to the user's prompt.
No MCP or API access: log from the ask alone, and continue.

## Step 2: Chart each item's open decisions

**Sharpen a vague item first.** Invoke `@@skill:reframe@@` once per epic or stub to
name its problem and terms, then `@@skill:sharpen@@` on each of its items. Keep each
rewrite for Step 5's body. A preference choice that sharpen leaves open is a Decision.
Grill a stub until it splits into entries that leave no Decision open.

**The test:** could the item's words name two different pieces of work, or does no
check outside the agent show it is done? Yes: sharpen it.

A performance goal names one count that a command prints, such as draw calls. A goal
with two readings ("draw instructions") or a bare time, which varies with the load, is
a Decision.

Apply `RADIN_LIB/radin-open-decisions.md` to each item. Look up every Fact first, in the
repo, its docs or the API, and keep each answer for Step 5's body. Then read the code
the item will change and tag each choice the edit forces that the entry's words do not
show, such as a name, a scope edge, a compatibility path or an error behavior. Settle
the item's remaining Decisions now, before the next item and before Step 5's list. An
item with no Decision asks nothing.

**Why:** `radin-batch` cannot ask mid-run, so every question left in an entry stalls
that run.

**The test:** can one question per Decision settle it, with no scope left to define?
Yes: the clear-prompt channel below. No: the grilling channel.

Pick the channel for the remaining Decisions. Take the first match:

- **The prompt is vague, the task is complex, or the answers are open-ended or depend on
  each other, or there are more than 3 Decisions:** invoke `@@skill:grilling@@` on them.
<!-- host:claude -->
- **The prompt is clear and up to 3 Decisions each have discrete options:** one
  `AskUserQuestion` call. Put your recommendation first, marked "(Recommended)".
<!-- /host -->
<!-- host:agents -->
- **The prompt is clear and up to 3 Decisions each have discrete options:** one ask per
  `RADIN_LIB/radin-ask-rule.md`.
<!-- /host -->
- **No Decision remains after the Fact lookups:** ask nothing.

**The test:** does Step 5's list show a question for the user to answer? Then it
belongs here. Step 5 asks only whether the split, the dependencies and the plan
verdicts are right.

**Never defer a Decision.** After "later", "not sure" or an unrelated reply, ask it
again with your recommendation first. The user may instead drop the item.

**The exception:** no user is present to ask (a sub-agent runs this skill). Record the
Decision as one body line,
`**Open decision:** <question>, <options>, <your recommendation>`, so
`radin-batch` asks it before execution instead of guessing.

## Step 3: Note any skill invoked for this item

If the request that raised the item explicitly invoked a skill (e.g.
`/radin-record /frontend-design make the accent color...`, or a skill ran earlier
and the item continues that work), record it as a standing instruction, even if it
looks redundant or wrong-fit to you: without the line a cold start re-implements
from bare text and never invokes the skill the user chose.

`/radin-record /other-skill <...>` means "record an instruction to run
`/other-skill` later", and never run `/other-skill` now. Treat `/other-skill
<...>` as the text to log: go to Step 1 with it as the item, log with
`--skill other-skill`, and stop.

## Step 4: Classify each item and note dependencies

Run `RADIN_CLI backlog list --meta` before you classify, and open the file of
each entry that may overlap. Find the entries each item shares a
file, function or behavior with, and the entries it builds on. An item that
passes Step 1's test against an **open** entry, one whose `RADIN_CLI backlog meta`
prints no `plan` line, joins that entry: Step 5 appends it there. Against any
other entry the item stays its own entry, ordered or related as below.

**The test for a dependency:** can this item be built and checked without the commit
of another item in the batch or on the backlog? No: note the other entry's exact title
for Step 5's `set-deps`, and say why it comes first in the dependent entry's
description. Yes: no dependency. A shared file only sets the order below. A
measurement or a study is a dependency only when its result decides what the item changes.

**Send a pilot first.** Three or more items that repeat one kind of work through the same
code, such as six bosses that each edit `kit.js`, would each solve the shared part alone.
Pick the item that settles that part, and make every other one depend on it. This
dependency holds although each item could be built without it. Say in each description
what the pilot settles. The others run in parallel once it lands.

**Place each entry in the global order.** Run `RADIN_CLI backlog order --report`
once and read where each item lands. Pick each new entry's priority from
`1 2 3 5 8 13 21` (higher runs first), so it runs after what it builds on and
before what builds on it. An existing entry whose slot the new entries make wrong
gets a new priority or new deps too.

**An epic depends on an epic** when no child of it can start before the other
epic lands. Note the pair for Step 5's `epic-set-deps`. An epic edge orders every
child after every task of the other epic, so a single child that builds on a single
task takes a task `set-deps` instead.

An entry that relates to an existing task without ordering it gets one body line,
`**Related:** <exact title>, <why they touch>`, so a later run sees the link.

Classify into exactly one category (conventional-commit vocabulary):

- **feat**: a new capability asked for (idea, feature request).
- **fix**: something broken or behaving incorrectly.
- **chore**: a maintenance follow-up (docs, tooling, cleanup).
- **refactor**: structure should change without behavior change.

An item that changes only `.md`, `.mdx`, `.rst` or `.adoc` files, and has no dependency
to or from a code item, goes to the epic `docs`: one lane that runs beside the code and
skips the lane gate.

Then group the rest by the code they change. Two or more items that change one product,
package or feature form an **epic**. Run `RADIN_CLI backlog epics` first. When an existing
epic covers that code (read it with `RADIN_CLI backlog epic-show <id>`),
reuse it. Else, when the item has kin in this batch, create a new epic. Else omit
`--epic`, and the CLI files the item under `maintenance`.

**The test:** does the epic's name say where its items change the code? A source, such as
an audit, a review or a date, is never an epic: its items go to one epic per area.

Then judge whether the item needs a plan before execution. Judge by `RADIN_LIB/radin-planning-rule.md`. An entry that needs no plan goes to an execution sub-agent, which implements from the entry alone.

Size each entry that needs no plan by `RADIN_LIB/radin-complexity-rule.md`. The
planner sizes an entry that needs a plan.

## Step 5: Append via the CLI

**Append right away.** Never ask the user to approve the granularity, the
dependencies, the split or the plan verdicts. Step 6 reports them, and
`radin backlog` edits a wrong entry afterwards.

An entry carries every decision it needs. Literal content in the
ask, such as an error string, a path, a snippet or an explicit constraint, belongs
in the `**Raised as:**` quote before anything is appended.

A cold start reads the body and nothing else, so quote rather than paraphrase.
Your paraphrase is the only version that survives. Name the behavior and each
file by its role, because the paths and snippets you would write yourself go
stale within a commit or two. Two exceptions stay verbatim: the `**Raised as:**`
quote, paths and snippets the user pasted included, and a snippet that encodes a
decision more precisely than prose can (state machine, schema, type shape),
trimmed to the decision-rich part.

For each new epic, create it before its items. The description holds the shared
context: what was being worked on, why it matters, the `**Raised as:**` quote, and
any `**Decision:**` line that applies to every child. A child inherits it, so a
child body keeps only what is specific to that entry.

```bash
RADIN_CLI backlog epic-add <epic-slug> <<'EOF'
<the shared context>
EOF
```

For each approved item:

```bash
RADIN_CLI backlog add <category> "<short title>" [--skill <skill-name>] [--acceptance "<criterion>"] [--planning needed] [--complexity low|medium|high] [--epic <epic-slug>] <<'EOF'
<the description: what was being worked on, the item close to how the user
stated it, why it matters>

<**Raised as:** and the triggering text verbatim, the user's words plus any
error string, path or snippet they pasted.>

<**Sharpened:** and Step 2's sharpen rewrite, when the item had one.>

<one **Decision:** <question -- settled answer> line per Step 2 answer, one
**Fact:** line per Step 2 lookup, then, in a sub-agent run only, each unanswered
Decision as an **Open decision:** line.>
EOF
```

Each `add` prints the bare id on stdout.

Pass Step 3's skill(s) as `--skill <skill-name>` (repeatable). The CLI composes
the canonical instruction sentence itself; never write it by hand.

Acceptance criteria live on the entry, not in the body: pass each criterion the
session already stated as `--acceptance "<criterion>"` (repeatable), as bare text
with no bullet and no checkbox. Never ask for criteria, never synthesise one.

Pass `--planning needed` on each approved entry whose verdict is "needed", and
`--complexity <low|medium|high>` on every other entry.

Then record Step 4's
dependencies, one call per dependent entry, always after all the adds:

```bash
RADIN_CLI backlog set-deps <dependent-id-or-title> <csv-of-ids-or-titles-it-depends-on>
```

Then record Step 4's epic dependencies and priorities, for the new entries and for
each existing entry Step 4 moved:

```bash
RADIN_CLI backlog epic-set-deps <epic-slug> <csv-of-epic-slugs-it-depends-on>
RADIN_CLI backlog set-priority <id-or-title> <1|2|3|5|8|13|21>
```

`epic-set-deps` replaces the epic's whole list, so pass the old epics with the new.
Run `RADIN_CLI backlog order --report` again. A `dependency override:` line that names
an entry you touched means a dependency has a lower priority than its dependent.
Raise the dependency or lower the dependent, and rerun until no such line remains.

**Shorten the plan.** Run `RADIN_CLI state lanes-plan`. While `rounds` is above `best`,
put each link of the `chain` line that you recorded through Step 4's dependency test.
Keep each link to a pilot. Clear a link that fails it with `set-deps`, and rerun until each link passes.

Pass an id when a title matches several entries.

For an item that joins an open entry (Step 4), append its body under its own
heading instead of an `add`:

```bash
RADIN_CLI backlog append <id> <<'EOF'
### <short title>
<the body, as for add>
EOF
```

Then pass the entry's old and the item's new criteria in one
`RADIN_CLI backlog set-meta <id> acceptance <criterion>...`, because the call
replaces the list. An item whose verdict is "needed" also gets
`RADIN_CLI backlog set-meta <id> planning needed`.

Only append to an existing entry. Never remove one or rewrite its text, because
a wrong join must lose nothing the user cared about.

## Step 6: Report back

**Reply:** how many entries were logged and which items joined an open entry,
with titles, categories, plan flags, priority and epic; each epic dependency added;
each existing entry whose priority or deps changed, old and new value; the
backlog path the CLI printed; `lanes-plan`'s rounds and best; the decisions settled, per entry, and in a
sub-agent run the questions left open. When nothing in scope rose to a loggable item, say so
plainly and write no vague entry to prove the skill ran.
