---
name: radin-tune
description: Use for /radin-tune in the radin repo. Finds where past radin runs lost time or tokens, and proposes changes to radin's own rules.
disable-model-invocation: true
argument-hint: "[--since YYYY-MM-DD] [--repos-root DIR]"
---

# Tune radin from its own usage

This skill improves radin itself. `/radin-learn` turns corrections into rules for any repo.

Make no paid model run, such as `claude -p` or `radin eval run --yes`.

## Step 1: Judge the last changes

Run `git log --grep '^Tune:' --format='%h %cs %s%n%b'`. Each `Tune:` trailer names a number and the value its change expected. Read that number again with `--since` set to the day the release that holds the commit was installed here. Give each one verdict:

- **Kept:** the number moved as expected on 20 or more tasks.
- **Revert:** the number is flat or worse on 20 or more tasks. Propose the revert in Step 4.
- **Too early:** fewer than 20 tasks. Propose no second change to that rule.

## Step 2: Collect

Build once with `cargo build -q`, then run both with the user's flags, `--since` 30 days back by default:

1. `./target/debug/radin stats --no-companions`
2. `./target/debug/radin stats --signals`

An empty table is a finding about the data, not about radin. Name it and draw no conclusion from it.

## Step 3: Find the bottlenecks

Read the tables in this order. Cost first: rank by `tasks` times `tokens/task`, not by a rate.

| Table | Look for |
| --- | --- |
| `radin routing` | A costly route with a low `retried%`, `debug%` and `refixed%`: its tasks may fit a cheaper route. A cheap route with high rates: its rule lets hard tasks through. |
| `radin roles` | A role whose tokens are high against `execution`. |
| `radin context load` | A file or prompt that many sessions load at a high `avg`. |
| `radin repos` | `blocked`, `failed` or `gate-red` high against `started`. |
| `Failure notes`, `User turns` | One cause in two or more sessions or repos. |

The routes hold different work, so a gap between two routes is a lead and never proof. For each lead, open at least three of its tasks: the commit, `radin state completed-show <id>` and the journal lines in that repo. Keep the lead only when all three show the same cause.

Then read the radin rule or code that decided it, and its bullet in `docs/agents/DECISIONS.md`. Drop a lead whose bullet already answers it, unless the new numbers contradict its **Why:**.

## Step 4: Propose

Give at most three proposals, largest saving first. Each one holds:

- the numbers and the task ids behind it
- the file and the exact edit, or the check to add when code can hold the rule
- the number that shows it worked, its value now and the value you expect
- what gets worse if the lead is wrong

**The test:** could the next run of this skill prove the proposal wrong? No: drop it.

Ask which to apply, per `lib/radin-ask-rule.md`. Edit nothing before the answer.

## Step 5: Apply

Apply each approved proposal as its own commit, with the checks of the `verify` skill. End the message with the trailer Step 1 reads:

`Tune: <table> / <row> / <column>: <value now>, expect <value>`

**Reply:** the verdict on each earlier change, the proposals with their numbers, what the user approved, and each table that held too little data to read.
