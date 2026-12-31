# Found while writing the designs of the joining curve

- **Slow measure of bodies with spline faces.** `measure` of a solid revolved from an outline with two spline pieces
  takes 10 to 14 s, and of a hollow pipe along one spline piece 5 to 12 s. Smallest input: revolve the closed outline
  `line, blend, arc, blend, line` of `src/sketch_curves/blend_curve/carafe.rs` once around the axis (0.15 s), then call
  `measure`. The volume is right to 6 decimals. So the designs note lengths and volumes of their own and do not call
  `measure`.
- **A pipe along a spline piece is slow.** `pipe` with a path `line, blend, line` of about 290 mm, 12 mm across, with a
  wall of 1.5 mm, takes about 4 s; without a wall 2 s. In `coolant_line.rs` only one of the three tubes is hollow for this
  reason.
