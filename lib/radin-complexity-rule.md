# Complexity rule

The one rule for sizing a task, which picks its execution model. `src/prompt.rs`
writes the fence into the gate prompt at the `COMPLEXITY_RULE` token.
`radin-record` Step 4 reads this file.

```
`complexity low` means the change is mechanical and low-stakes: every edit is
known before it starts, no step needs measuring, tuning, debugging or a device
run, and a mistake touches no user data, money, auth or release. Anything else
is `complexity high`, and so is any doubt. Judge the work, not the category: a
chore can be hard. A low task gets its first attempt on the cheaper model.
```
