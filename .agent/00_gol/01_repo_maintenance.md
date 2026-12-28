# How the repository is kept

**One place for each kind of truth.** Everything else links to it.

| What | Where |
| --- | --- |
| what a function does, its units and limits | the comment beside it |
| what a crate can and cannot do | its README |
| how a decision is made | [`.agent/specs/`](../specs/01_exact_decisions.md) |
| which operations exist | [docs/operations.md](../../docs/operations.md) |
| what is validated, what is proved, what is left | [docs/validation.md](../../docs/validation.md), [written by a program](../specs/04_validation_report.md) |
| what a design is meant to be | the README in its folder in `designs/`. The code follows it, and its tests read the table of settings there |
| what changed | [kernel/CHANGELOG.md](../../kernel/CHANGELOG.md) |
| what comes from others | [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) |

**Branches.** `main` always builds and passes. Work happens on a branch, one subject each, and comes in by pull request. Somebody other than its author reads it.

**The check on GitHub** stays light: rules, form, lint, the examples and the quick ones of the judged cases. All tests take more than an hour. They are run by hand before a pull request, or on GitHub with a button (Actions, check, Run workflow).

**Deleting.** What nothing uses may go, in a commit of its own. A test goes only together with what it tests, or with the reason why it was wrong. Licences and notices stay.

**Words.** Short and simple. A table or a picture instead of a paragraph where it says the same.
