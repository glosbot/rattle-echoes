# How this kernel is written

## Structure

- **A README for each crate**: what it is for, what it holds, its method, its limits, and what is not written yet. Whoever writes a function takes it off that list.
- **One direction.** The order of the crates is the table in [README.md](README.md). A crate uses only crates above it, in its tests only crates of this folder.
- **It stands alone.** Nothing in this folder reads a file outside of it, or names a customer, a design, a person or a plan. Tests that need such things live with the program that uses the kernel; what they taught becomes a small invented case here. A test may read files that anybody can have, such as installed fonts, when it is `#[ignore]`d and says how to make its table.
- **One module, one job.** Name it after what it does. Above about 500 lines, look for the second job in it; 800 is the limit for a file in `src/`.
- **Small surface.** Everything is private until another crate needs it. What a program outside may build on is only what [`echoes_kernel`](echoes_kernel/src/lib.rs) hands on: a new function comes into its list, or it stays among us. `lib.rs` holds the crate's comment, its modules and its `pub use`, no functions.
- **No second way.** Search before you write a helper: vectors, matrices, signs, small linear systems and the search for a root are in `num`, curves and surfaces in `geom`, the least-squares steps of the solver in `sketch/src/solver/rows.rs`.

## Code

- Every public item has a comment that says what it means: units, which side, what happens at the limits. Give the reason where the code cannot. For a method from a book or paper, name it.
- Units are millimetres and radians. A tolerance is a named constant with its unit and its reason.
- **Errors, not crashes.** What an input can cause returns `num::Error`: `refused` if it cannot be done, `limit` if only this program cannot do it, `missing` if nobody has written it, `broken` if a check of the kernel failed. No `unwrap`, `panic!`, `todo!` or `unimplemented!` in `src/`, except in test modules. `expect` only for what cannot happen, and its text says why. The one other type of error is `io::Error`, because a fault in a file is only of use together with its place there; `?` turns it into `num::Error`. An `assert!` only for a duty of the caller that no type can express, and the comment of the function then has a sentence that begins with "Panics".
- **Never a quiet substitute.** No result with something left out, no wider tolerance than the caller's.
- Same input, same bits.
- No `unsafe`, no outside packages, no procedural macros beyond the plain derives. Rattle has to compile every file; `static` tables use struct literals.
- A `macro_rules!` is allowed where it removes real repetition. Its comment shows what one call of it makes.
- `rustfmt`, then no finding from `clippy`. The few lints that do not suit numerical code are switched off in [Cargo.toml](Cargo.toml), each with its reason. Beside the code only for one function, with its reason there.

## Tests

- In `tests/`, with their data. What is private is tested in a module `tests` of its file. Each public function has one ordinary case and its limits: empty, touching, equal, far from the origin.
- An expected value says where it comes from: worked out by hand, computed with fractions, or another kernel, named with its version. Never the kernel's own output.
- A mistake that was found becomes a test before it is corrected.
- A test that is slow or needs something special is `#[ignore = "reason"]`, so it is counted as left out.
- Small programs that show how to use the kernel are in [`echoes_kernel/examples`](echoes_kernel/examples). [A test](echoes_kernel/tests/examples.rs) takes them in with `#[path]`, runs what they make and compares it with numbers worked out by hand.

## Copied source

It keeps its licence text and its author, and the file names the project and the commit it comes from. Ask before copying anything under a licence that is not MIT, BSD, Boost, Zlib or Apache 2.0.

## A change

One subject per commit, its first line says what is different for the one who uses the kernel. Behaviour that changes goes into [CHANGELOG.md](CHANGELOG.md).
