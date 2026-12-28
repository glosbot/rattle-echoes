# Joining in

Small changes are welcome as a pull request. For a large one, open an issue first, so that nobody works for nothing.

1. Read [how the kernel is written](kernel/CONTRIBUTING.md). It is one page.
2. Write the test first: a case whose answer you worked out by hand, or that another kernel computed. Name which one.
3. Before you send it, in `kernel/`, or in the folder above it for `framework/` and `designs/`:

   ```
   cargo test --release -p geom     # the crate that you change, as often as you like
   cargo test --release --workspace # all of them, once at the end: more than an hour
   cargo clippy --workspace -- -D warnings
   cargo fmt --all
   python3 tools/lint.py            # in the uppermost folder
   ```

4. Say in the pull request what you ran and what you did not run.

A new operation: [the way step by step](.agent/skills/01_add_an_operation.md). A new design: keep it in [a project of your own](docs/your-own-design.md). The three here are examples, and more of them make the repository heavier, not better.

**Do not read or copy the source of other geometry kernels for it.** Books, papers and what you measure on results are fine. Copied source needs a question first, see [the rule](kernel/CONTRIBUTING.md#copied-source).

## Licence of what you send

It comes in under the licence of its folder: [PolyForm Noncommercial](kernel/LICENSE) in `kernel/`, [MIT](LICENSE.md#mit-license) everywhere else. Companies pay for the kernel, and that keeps the project going. So before the first pull request is merged, its author agrees to [the contributor licence agreement](CLA.md) with one sentence. You keep what is yours; the owner may also give it to companies under a contract.

AI agents may do the work. A person sends it and answers for it.
