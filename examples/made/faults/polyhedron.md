# polyhedron (the claws of the diamond ring)

## Join of a torus and a cylinder of the tube's own radius that starts inside the tube

The smallest input found:

- `torus`: axis at (100, 0, 0) along z, major radius 13.6, minor radius 3.
- `cone`: from (109.6, 9.6, 0) with radius 3 to (131, 31, 26) with radius 2.6.
- `join` of the two.

What came out: a solid that the kernel calls sound, with 3329.870240 mm³ and 2263.935003 mm². OpenCascade reads its
STEP file as 3328.563111 mm³ and 2263.746164 mm².

What should come out: the same numbers from both (or a refusal).

A ring with four such claws (cones bent at a knee) gave one solid that OpenCascade calls not valid.

The design avoids it: the claws are bent pipes that stand on a flat plate, and nothing is joined.
