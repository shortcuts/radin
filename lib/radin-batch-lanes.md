# Shared: radin-batch Lane Sync and Parked Tasks

`radin-batch` reads this file in lanes mode (`RADIN_CLI state lanes-show` prints `mode<TAB>lanes`).

Before each lane task, run `RADIN_CLI state lane-sync "<id>"` and route on the first field of its line.

- `current` or `skipped`: dispatch the task.
- `synced`: dispatch the task.
- `conflict` (exit 3): run `RADIN_CLI prompt sync "<id>"`, then dispatch one sub-agent (`name: "radin-sync"`, the printed `model` and `effort`, when printed) with `Read <the printed prompt path> and follow it.`

Route the sync agent's last `STATUS:` line.

- `SUCCESS`: run `RADIN_CLI state lane-sync "<id>"` again. Expect `synced` or `current`, then dispatch the task.
- `FAILED`, or a last line that is not a `STATUS:` line: run `RADIN_CLI state lane-sync "<id>" --abort`, then `RADIN_CLI state set-status "<id>" failed "<reason>"`. The lane moves on to its next ready task.

A `parked<TAB>` line in a `task-report` output means the task's unfinished work is committed on its lane and lands on the base with the lane. Print the line verbatim and keep the lane running.

## Merge queue

After each lane task's `task-report`, and when a lane has no ready task left, run `RADIN_CLI state lane-queue "<epic>"`. An `empty` line goes straight to `RADIN_CLI state lane-done "<epic>"`. In `mode main` it prints nothing and exits 0: run `RADIN_CLI state lane-done "<epic>"` directly. Otherwise loop `RADIN_CLI state lane-merge` and route on the first field of its line.

- `merged`: run `RADIN_CLI state lane-gate "<epic>"` and route it as in Gate.
- `waiting` or `paused` (exit 2): stop the loop. The next `lane-done` frees the queue.
- `held`: loop.
- no output (exit 1): the queue is empty. Stop.
- `conflict` (exit 3): run `RADIN_CLI prompt sync --lane "<epic>" "<dir>"`, then dispatch the sync agent exactly as above.

Route the conflict agent's last `STATUS:` line.

- `SUCCESS`: loop.
- `FAILED`, or a last line that is not a `STATUS:` line: run `RADIN_CLI state lane-merge --abort`, which holds the lane on its branch, then loop.

## Gate

Route the first field of each `lane-gate` line.

- `green`: run `RADIN_CLI state lane-done "<epic>"`, then loop `lane-merge`. A lane with a ready task keeps running.
- `run` or `retry`: run `RADIN_CLI prompt gate --lane "<epic>"`, then dispatch one sub-agent (`name: "radin-gate"`, the printed `model` and `effort`, when printed) with `Read <the printed prompt path> and follow it.` Run `RADIN_CLI state gate-fix "<hash>"` for each hash after `fixed in` in its last line. Run `RADIN_CLI state lane-gate "<epic>" --report "<its last line>"` and route the result.
- `red`: print the fix id. Run `RADIN_CLI state lane-done "<epic>"`, then loop `lane-merge`. `lane-next` starts the hotfix lane in the first free slot, and `lane-merge` prints `paused` until its gate is green.

## Recovery

Run `RADIN_CLI state lanes-recover` in Phase 0. No output (exit 1) means nothing is left over. Print each `parked`, `committed`, `kept` and `dropped` line verbatim.

Route each `merged` line as in Gate. Then loop `RADIN_CLI state lane-merge` as in Merge queue. A `queued` line waits for that loop. A `kept` lane stays on its branch and the end-of-batch report names it.
