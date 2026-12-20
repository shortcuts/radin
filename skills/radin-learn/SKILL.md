---
name: radin-learn
description: |
  Use for /radin-learn. Turns corrections repeated across radin repos into
  rules or checks.
<!-- host:claude -->
disable-model-invocation: true
argument-hint: "[--since YYYY-MM-DD] [--repos-root DIR]"
<!-- /host -->
---
# Learn From Corrections

## Step 1: Collect

Run `RADIN_CLI stats --signals --since <date>`, with the date 30 days back unless the user gave one, and `--repos-root` when the user named one. It prints two tables: the user turns that redirect an agent, and the newest failure notes per repo and event.

## Step 2: Cluster

Group the rows that share one cause: the same mistake, the same missing rule, the same failing check. Keep a cluster only when it holds at least two rows from different sessions or repos, or one turn that states a rule outright ("never X", "always Y").

**The test:** could one sentence of instruction, or one check, have prevented every row in the cluster? No: split it or drop it.

## Step 3: Locate the fix

For each kept cluster, read the instructions that applied where it happened: the repo's `AGENTS.md` and `CLAUDE.md`, the user's global instructions
<!-- host:claude -->
(`~/.claude/CLAUDE.md`)
<!-- /host -->
and the radin skill or lib file named in the rows. Give each cluster one outcome:

- **New rule.** No instruction covers it. Name the file the rule belongs in and write the one sentence.
- **Enforce.** An instruction covers it and agents still broke it. Name the check, hook or test that can fail on it, per `/radin-prompt-audit` Step 6.
- **Drop.** A one-off, or already fixed by a later commit.

## Step 4: Record

Ask which clusters to keep, per `RADIN_LIB/radin-ask-rule.md`. Hand each kept cluster in this repo to `/radin-record`, worded with its outcome, the evidence rows and the target file. For a cluster owned by another repo, print the entry with that repo's path, for the user to record there.

**Reply:** one row per cluster: outcome, target file, the sentence or check, and its row count. Then the other-repo entries, and the date range the signals covered.
