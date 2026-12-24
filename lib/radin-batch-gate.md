# Shared: radin-batch Session Gate

`radin-batch` reads this file at Phase 4.5, once per session that recorded a commit.

Run `RADIN_CLI prompt gate`. Exit 1 means that no commit waits for a gate: skip the gate. Otherwise dispatch one sub-agent (`name: "radin-gate"`, the printed `model` and `effort`, when printed) with `Read <the printed prompt path> and follow it.`

Run `RADIN_CLI state gate-fix <hash>...` for every hash after `fixed in` in a `STATUS: SUCCESS` line.

A `SUCCESS` line with a `filed` list means that the gate reviewed and ran no check yet. Run `RADIN_CLI state gate-filed <id>...` with those ids. The entries are `pending` steps, so go back to Phase 4. When the loop exits again, follow this file once more: `prompt gate` then prints the full checks with no review.

Run `RADIN_CLI state gate-done` on a `SUCCESS` line with no `filed` list. Phase 5 then reports the session as checked.

A `FAILED` or `INCONCLUSIVE` line, or a last line that is not a `STATUS:` line, goes to the user after the Phase 5 summary, verbatim.
