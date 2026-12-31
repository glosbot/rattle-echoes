# Pipe

No wrong result was found. One thing is slow, one is refused.

## A hollow round pipe along a path with many bends takes long

Input: `pipe` with a round section of 24 mm and a wall of 2.5 mm, corners cut, along one path in space of straight
pieces joined by quarter circles of 13 to 54 mm radius (a heating coil of 4 to 6 runs, about 3 to 4 m long).
Came out: a right body, but it took about 12 to 20 s to make, on a busy computer. The same path with a full section
took about 7 s less. Expected: a few seconds, as the parts are only cylinders and pieces of tori.
In the design `pipe_tank` the coil is therefore a full bar and only its two ends are hollow tube.

## A pipe along the border that a cut left in a free surface is refused

Input: the back of a chair with an oval hole, as the test `a_back_with_a_hole_for_the_hand` in `kernel/feature/tests/thicken/more.rs`
makes it (a free surface through 8 x 5 points, cut with `trim` by a slanted ellipse of 15 x 6 mm half axes). Then `pipe`, round, 0.8 mm,
`PathCorners::Cut`, along the edge of the hole.

- Came out: refused, "the path bends more tightly than the outline is wide, or leads along its plane".
- Should have: a ring. The edge bends with radii above 2 mm. It is a spline of 333 points; perhaps `trim` leaves pieces in it
  that have hardly any length, as in the fault of `ruled` that came from the same edge (not proved).
- The same with a bowl of 40 x 40 mm and an ellipse of 8 x 4 mm works, in 0.14 s.
- Along the outline of the design `thicken/moulded_chair`, a closed spline cut through the same kind of surface, the pipe did not
  end within 6 minutes. That design shows its border as short straight rods.
