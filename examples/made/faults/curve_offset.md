# Kernel faults met while writing the designs of curve_offset

## Areas between curves beside a closed spline give very heavy STEP files

Input: `Spline::through_with(points, true, &[None; 9])` through (-165,0) (-115,-85) (0,-70) (110,-90) (170,0) (115,85)
(20,60) (-30,55) (-115,85), all at z = 0; `offset(Vec3::Z, 20, 1e-7)` and `offset(Vec3::Z, -20, 1e-7)`; the area between
the two pushed up by 4 mm with `feature::extrude`, and four such strips and boxes beside it.

Came out: the body is made at once, but its STEP file has 13 MB, with border curves of about 5000 control points (a
curve beside the spline has about 400, the surfaces of the extrusion about 460). OpenCascade had not finished measuring
it after 8 minutes. A limit of 2e-5 for the offset gave the same size.

Expected: border curves about as large as the curves they come from.

The design `model_railway` uses a loop of one line and three arcs instead, whose curves beside are exact.

## A round rod along a curve beside a spline takes minutes

Input: `Spline::through_with(points, false, &[None; 9])` through the nine points (10 i, 9 sin(1.1 i), 4 cos(0.7 i));
`offset(Vec3::Z, d, 1e-4)` for d = 3, -3, 6 and -6; a circle of radius 0.5 along each with `feature::sweep`.

Came out, with a program that Rattle has optimized: the rod along the spline itself (11 control points) takes 0.35 s and
has 65,000 triangles. Along the curves at 3 and -3 (79 points, degree 5) it takes 10 s and 1.2 s and has 348,000 and
210,000. At 6 and -6 (94 points) it takes 351 s and 237 s and has 963,000 and 644,000. The narrowest bend of the curves
is much wider than the rod.

Expected: about the time and the triangles of the rod along the spline. The example `show/curves` shows the curves at 3
and -3 only.
