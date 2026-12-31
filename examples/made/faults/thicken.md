# What `thicken` cannot do yet

## Two pairs of smooth neighbours at one sharp edge whose joints lean to it

Two smooth joints end at one place of a sharp fold, one from each side, and lie more than 0.000001 mm apart there once the faces are moved.
A smallest input is not known.

- Came out: `Fault::Missing`, "a wall at a corner in which two smooth edges meet a sharp one and that falls apart".
- Should have: a solid whose other skin has a short edge there, on which one of the round faces cuts the other pair.
- `shell` and `offset` say the same (`feature/src/walls/edge.rs`).

Repaired: the tip of a pyramid over a rectangle, where four faces share no place any more once they are moved. It becomes a ridge
(`feature/tests/thicken/refused.rs`).
