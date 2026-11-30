# Test rule

The one rule for tests. `src/prompt.rs` writes the fence into the execution
prompt at the `TEST_RULE` token. `radin-review-core.md` and
`radin-prompt-audit` check tests against the same rule.

```
A test earns its place only when it fails on a regression, and only then.
Before you add or change a test, answer these four questions. A missing answer
means you add no test.

1. Which behavior does it guard? A behavior is what a caller observes: a return
   value, an error it branches on, state it reads back, or an effect on an
   outside system. A private helper, a call order or intermediate data is not.
2. Which regression makes it fail?
3. Why does no existing test catch that regression? Extend the owning test or
   add a row to its table instead of a near-copy.
4. Does it need an export, flag or hook that no production caller uses? Test at
   the real boundary instead.

**The test:** break the behavior and the test fails; change only the internals
and it still passes. Rewrite or delete a test that fails either check.

Drive the code through its public interface with a concrete input. Write the
expected value as a literal from the requirement. Assert the error type a
caller branches on, not its message. Pair "this never happens" with a case
where it does happen.

Never add a test that:
- is always skipped, unless the skip names a ticket or a flake to fix.
- asserts nothing, or only prints.
- asserts that a constant equals its literal, that a constructor stores its
  arguments, or that a value which cannot be nil is non-nil.
- computes its expected value with the logic under test.
- tests the standard library or a dependency.
- repeats the inputs and assertions of another test.
- reads private state that a public method, output or status page shows.
```
