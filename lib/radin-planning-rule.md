# Planning rule

The one rule for whether a task needs a plan before execution. `src/prompt.rs`
writes the fence into the gate prompt at the `PLANNING_RULE` token.
`radin-record` Step 4 and `radin-review` Step 5 read this file.

```
An entry needs a plan when its approach has a real alternative, or when it adds
a module boundary or a data shape. Any other entry needs none. The number of
files never decides: a renamed type can touch every file and has one approach.
```
