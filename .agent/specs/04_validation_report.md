# The validation report

[docs/validation.md](../../docs/validation.md) says what of the kernel is validated, what is proved and what is left. It is the first page to read before you choose work, and the last one to renew when the work is done. A program writes it, so it cannot say more than its sources do.

## Use it

- **Before you choose work**: take something from "What is left". Everyday modelling comes first, then what is in the code but not validated.
- **Before you say that something works**: look up its row. "In the code" means that nobody has shown it.
- **Before you change a crate**: see whether it is proved. Your change makes its proof, and those of all crates above it, out of date.

## Renew it

| You have | Change | Never |
| --- | --- | --- |
| written a variant | its line in [docs/operations.md](../../docs/operations.md): state `in the code` | a higher state without a test |
| compared it with OpenCascade or OpenSCAD | state `compared`, with a link to the test and the number of cases | count a case that you did not run |
| tested it by a formula or by hand | state `own test`, with a link to the test | |
| found an operation that is not in the list | a new line, state `missing` | leave it out because it looks bad |
| found a wrong answer | a test with `#[ignore = "open: what is wrong"]` | weaken a test until it passes |
| repaired one | take that `ignore` away | |
| changed code in the kernel | nothing by hand. With Rattle: `python3 prove.py prove` in `kernel` proves again what is out of date. Without: say NOT RUN | edit `kernel/proved.json` |
| written a contract and proved it | `by` of its claim in [kernel/claims.toml](../../kernel/claims.toml), as `crate: function` | make the claim smaller so that it fits |
| found something else that is worth a proof | a new claim, with `next` | write there that it is proved |

Then, in the same commit:

```
python3 tools/validation.py          # writes the report
python3 tools/validation.py check    # GitHub asks this too, and refuses a report that is not the newest
```

## Its words

- **Proved** only for what Rattle has shown for every input. The table of proofs says what that is. "No undefined behaviour" says nothing about shapes.
- **Compared**, **own test**, **validated** for what tests have shown: for their cases, not for all sizes.
- Never "verified", "correct" or "safe" for the kernel or for an operation.
- **Out of date** is no disgrace. A report that hides it is.

## Where its lines come from

| Part | Source |
| --- | --- |
| validated operations, what is left to write and to validate | [docs/operations.md](../../docs/operations.md) |
| proofs | `kernel/proved.json`, written by `kernel/prove.py` with checksums of the code. `python3 kernel/proved.py` compares them with the code of today |
| what is left to prove | [kernel/claims.toml](../../kernel/claims.toml) and the contracts in `kernel/proved.json` |
| known faults | the tests in `kernel/*/tests` with `ignore = "open: …"` or `"known fault: …"` |

A new part of the report needs a source of its own, not a sentence in [tools/validation.py](../../tools/validation.py).
