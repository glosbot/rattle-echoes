# num

Points, vectors, matrices, signs that are always right, and the error type of the kernel. It needs no other crate.

## What it holds

| | |
| --- | --- |
| `Vec2`, `Vec3` | a point or a direction, with the usual arithmetic, `dot`, `cross`, `length` and `unit` |
| `Matrix` | where the three axes and the origin go: moves, turns, mirrors, scales. `a.then(&b)` does `a` first. `even_scale` says whether a circle stays a circle |
| `side_of_line`, `side_of_plane` | on which side of a line or a plane a point lies, never wrong by rounding |
| `sign_of_sum` | the sign of a sum of products of three numbers, exactly |
| `add`, `sum_of_products` | the rounded result and what the rounding left out |
| `functions` | sine, cosine, tangent, their inverses, `sinh`, `cosh`, `exp`, `ln`, `cbrt` and `hypot`, with the same bits in every build. The kernel doesn't call them yet |
| `solve` | the solution of a small linear system, or that there is none |
| `root`, `root_of_system` | where one function, or several with as many unknowns, are 0: Newton's method that stays inside bounds |
| `Error`, `Fault`, `Result` | why something did not work |

## Example

```rust
use num::{Vec2, side_of_line};
use std::cmp::Ordering;

// 0.1 + 0.2 is not 0.3, and the side says so.
let (a, b) = (Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0));
assert_eq!(side_of_line(a, b, Vec2::new(0.3, 0.1 + 0.2)), Ordering::Greater);
```

## Method

A geometric program goes wrong when two decisions about the same points contradict each other. So `side_of_line` and `side_of_plane` first compute the plain determinant and compare it with the largest rounding error that it can have. Nearly always that settles it. Otherwise all products are written out as sums of numbers of 64 bits that lose nothing, and the sign of the exact sum counts. The answer `Equal` therefore means exactly in line or in the plane, not nearly.

`tests/signs` holds cases from `signs.py`, which computes them with Python's fractions.

## Faults

An `Error` has a kind (`Fault`) and a text for people. The kind decides what a program can do about it:

- `Refused`: it cannot be done with these inputs, such as a rounding that is larger than its edge. Another size may work.
- `Limit`: this program cannot do it, but the inputs make sense and another program could, as with a face that needs more than four million triangles. Nobody may read it as `Refused`: a result without that part is not complete. `Fault::lacks_answer` is true for it and for `Missing`.
- `Missing`: it is not written yet. The answer is never a guess instead.
- `Broken`: a check of the kernel failed. This is a fault in the kernel; `case` may hold what it takes to repeat it.
- `Argument`, `Name`: for layers above that call the kernel from a script.

## Limits

- The signs are right for all finite numbers. They panic when they meet one that is infinite or not a number: check input from files before.
- `length` is right without overflow; `dot` and `cross` are the plain formulas. Where terms cancel, use `sum_of_products`.
- `Matrix` holds nothing but the axes and the origin: no perspective.

## Copied source

`src/functions/` comes from Rattle's library, which took parts from LLVM's libc, CORE-MATH, Arm's optimized routines, Go and Julia. Only the arithmetic with two floats, `pair.rs`, is our own, after Knuth and Dekker. [third_party/NOTICE](third_party/NOTICE) says which file has what from whom, and the licences lie beside it.

Its results are compared with Rattle's library bit for bit, for 20,000 arguments per function, and with right values of 420 digits. That they are right is not proved. Built by Rust, the functions take up to three times as long as those of the C library; with the build flag `-C target-feature=+fma` a fifth to a half of its time: `cargo test --release -p num --test functions -- --ignored --nocapture` measures it.
