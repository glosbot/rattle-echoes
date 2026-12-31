# Found while making the Minkowski sum of bodies

All numbers are from `SUMS=600` of `random_sums_of_crossed_blocks_are_the_union_of_their_parts` in
`feature/tests/minkowski.rs`: two crossed blocks plus a ball or a block.

## `body::join` of bodies that share round faces

The parts of one body, each with the same ball added, share planes, cylinders and balls. Joined in one call of `body::join`:

- 106, 124, 170 and 570 gave a body with a triangle 0.010 to 0.015 mm beside its surface. `body::topology` refuses it,
  `join` itself does not.
- 148 kept crumbs of faces of about 1e-6 mm².
- 434 has triangles folded back on one cylinder (6.3e-4 mm² of them). All stay within 0.002 mm of their surface and
  the volume is right, so neither `topology` nor `measure` notices; the area is 0.001 mm² too large.

Joined in another order these bodies come out right. `feature::minkowski` therefore looks at each result and tries up to 13
orders (`joined` in `feature/src/minkowski/mod.rs`); when all have flaws of the last two kinds it hands on the one with fewest.
To see the fault: replace that function by one `body::join` of all.

## `feature::split` along a plane that nearly holds an edge

51 ends in "split: two triangles have the corners 21 22 23", the only one of the 600 that is not made. It is a clear error, no
body is handed on.
