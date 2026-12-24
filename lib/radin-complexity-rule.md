# Complexity rule

The one rule for sizing a task, which picks its execution model. `src/prompt.rs`
writes the fence into the gate prompt at the `COMPLEXITY_RULE` token.
`radin-record` Step 4 reads this file.

```
Judge the work, not the category: a chore can be hard.
`low`: mechanical. Every edit is known before it starts.
`medium`: well scoped. The entry names the change and the check that proves it,
and one obvious approach covers it.
`high`: the rest. The cause or the approach is still open, a step needs
measuring, tuning or a device run, or a mistake can reach user data, money,
auth or a release.
In doubt, go one level up. The level picks the model of the first attempt, and
a retry runs on the strongest model.
```
