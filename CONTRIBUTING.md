# Contributing to radin

## Test a change

```sh
make lint
make check
make test
```

`make lint` rewrites files. `make check` only reports, and CI runs it.

Optional: `make verify-hosts` runs the real opencode and codex CLIs against a temporary install. Add `VERIFY_ARGS=--install-missing` to fetch the pinned CLIs with npm.

## Measure a TUI render change

```sh
make bench-tui
```

It prints the median and max key-to-frame time. Run it before and after the
change. It stays out of `make test` because timing depends on the machine.

## Measure a prose edit

Run a `SKILL.md` or `lib/radin-prompt-*.md` edit before you keep it when the
edit claims to change agent behaviour. `make test` cannot do this: it makes no
model call.

`/skill-creator` owns the run. Use its "Improving an existing skill" flow:
snapshot the old version as the `old_skill` baseline, run both on the same
prompts, then use its blind comparison (`agents/comparator.md`). Its
comparator is blind to which output is which. These rules also blind the
candidate, which `/skill-creator` leaves open:

1. Write each test prompt as the request a user would type. Keep the words
   eval, test, judge, rubric, score, compare, candidate and benchmark out of
   every prompt, directory and file name a candidate sees.
2. Give each candidate its own scratch repo, with project-shaped names and a
   backlog seeded through `radin backlog add`.
3. Never ask a candidate which skills or rules it applied. Grade that from
   what its transcript shows it read and from the shape of its output.
4. Tell no candidate that other candidates exist.
5. Have one judge score every variant on one scale. Show it each output under
   a sanitized label (A, B, shuffled per prompt) with no variant, path or
   candidate name in the text.
6. Run the judge on a model family the candidates do not use.
7. Read every output yourself. When you disagree with the judge, suspect the
   rubric before the variant.

Keep the edit only when the comparison favours it. A tie means the edit fails
the no-op test in AGENTS.md: delete it.

### Replay real tasks

An edit to a leaf prompt (`lib/radin-prompt-*.md`, `lib/radin-leaf-contract.md`
or a rule it includes) also replays real tasks. Each task that lands with a
commit leaves a fixture under `.radin/state/fixtures/`, and `radin eval list`
prints them.

1. Render the candidate: `RADIN_ASSETS=$PWD ./target/debug/radin eval render /tmp/cand`.
   The baseline is your installed `~/.radin`, or another rendered home given with `--baseline`.
2. In a repo with fixtures, run `radin eval run --candidate /tmp/cand --check '<the repo test command>'`.
   It prints the number of `claude -p` runs it would spend.
3. Add `--yes` to spend them. Each trial runs in a worktree at the task's
   parent commit, and the default is `-k 3` over the 5 newest fixtures.

A fixture passes when all k trials report `SUCCESS` and pass `--check`. Keep
the edit only when the candidate's pass^k count is at least the baseline's.

## Tune the plan review from recurring findings

Run `radin state finding-classes` and read its `recurring` line. It lists the plan
sections that review findings reached in at least `--min` distinct tasks
(default 3). For each listed section, add one check to the Standards brief in
`skills/radin-plan/SKILL.md` Step 4, in the brief's own shape:
`Also report every <what the section's entry omits>`, ending with
`(recurring: <section>, added <YYYY-MM-DD>)`. Remove the sentence once
`radin state finding-classes --since <added date>` no longer lists its section
and its header reports at least `--min` tasks completed since that date.
