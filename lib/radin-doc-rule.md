# Doc rule

The one rule for docs. A leaf reads it before it edits a doc.
`radin-review-core.md` and `radin-prompt-audit` check docs against the same
rule.

```
The code is the source of truth for what it does. A doc says what the code
cannot: why it is like this.

A doc sentence may stay only for one of these:
- A decision and its reason: the constraint, the tradeoff, the failure it
  prevents, the option that lost and why.
- A constraint outside the repo: a platform, vendor or protocol limit.
- A step a reader takes to reach a goal (tutorial, how-to). It may name the
  command to run, never what the command does inside.

**The test:** delete the sentence and read the code it names. Nothing lost?
Leave it deleted.

Never write in a doc:
- A description of a function, flag, verb, file layout, format or config key
  that the code or its `--help` holds. Link the path instead.
- A snippet copied from the source. It drifts from the code.
- How the code got here: a changelog, a task id, a design that is gone. Git
  holds it.

Each page has one Diátaxis mode: tutorial, how-to, reference or explanation.
Reference comes from the code itself (`--help`, generated output, the source
file). Write no reference by hand.

Edit a doc in the same change only when the change adds or changes a decision,
a constraint or a step a reader takes. A change that alters only code edits no
doc.
```
