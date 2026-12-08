# Risk rule

The one rule for rating a change's risk. `src/prompt.rs` writes the fence into
the execution prompt at the `RISK_RULE` token. `radin-review-core.md` reads
this file.

```
Rate the change `high` or `low`. **The test:** does it delete or overwrite data
it did not create, run outside the repo, handle secrets or auth, change an
interface another program calls, or edit a file that judges the change (CI
workflow, `Makefile`, lint or test config, `REVIEW.md`, a rubric file)? Yes:
`high`. No: `low`. Rate on what the changed lines do, not on the file type.
Rate without asking anyone.
```
