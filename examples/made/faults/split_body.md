# Divide a body: faults of the kernel

## A parting surface with two spline ramps is not made longer

- In: a block of 140 x 60 x 52 mm with a hollow in it. The knife is one surface body, 40 mm wide, so it ends inside the
  block: in the x-z plane a line, a spline, a line, a spline and a line, pushed along y. Each spline is fitted through two
  points, 14 mm apart in x and 10 mm in z, with a level direction at both ends. `split` with `extend: true`.
- Out: refused with "split: the knife turns back when its spline surface is made longer".
- Should be: two halves. The surface only has to go on along y, the direction in which it was pushed, where it cannot
  turn back.
- The design `mould` makes each ramp of two arcs instead. A smaller input than this one was not tried.
