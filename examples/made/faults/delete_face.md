# delete_face: roundings that run into each other are not taken away

Raised by `delete_face`. `fillet` makes the rounded body without complaint, and `topology` and `measure` take it.

Smallest input found, in millimetres:

1. A block from (-18, -34, 0) to (18, 30, 24), extruded.
2. A round boss of radius 14 about the upright axis through (0, -14), from z = 23 to z = 34, joined to it.
3. A bore of radius 5 on the same axis, cut through both.
4. `fillet` with radius 2.5 on the straight edges of the outline at z = 0 and z = 24 and on the circle where the boss
   leaves the top. The rounding at the foot of the boss reaches to 16.5 from the axis, the rounding of the side edges
   begins at 15.5: they run into each other. Faces 21, volume 58381.337 mm³.
5. `delete_face` with all nine rounded faces (the walls of the boss and of the bore are not named).

| Block | Boss | Came out of `delete_face` | Should have |
| --- | --- | --- | --- |
| upright edges sharp | radius 14 | refused: "faces 19 and 18 do not meet near 0.000 -14.000 24.000" | the sharp body of step 3, 58783.2 mm³ |
| upright edges bevelled with 6 | radius 14 | refused: "the border of face 4 does not close near -15.500 -8.345 24.000" | the body of step 3 with its bevels |
| upright edges sharp | radius 8, so the roundings stay apart | right: 54636.266 mm³ | |

A boss of radius 13, where the two roundings only touch (on the block of 36 x 50 x 10 with a boss without bore,
rounding 2.5 on the top edges and the foot), is refused too: "face 2, on a cylinder: a face with 1 borders that run
around its surface is not written yet (package body)".

## A knob is refused at two sizes of its roundings, between sizes that work

- Input: `delete_face_knob` at its start values, but with `round` = 1.501 or 1.67 mm (star with 5 lobes, 20 mm thick,
  bevels of 4 mm, roundings above and below and at the foot of the hub).
- Came out: refused, "face 2, on a cylinder: a face with 1 borders that run around its surface is not written yet
  (package body)".
- Should have: the three stages of the knob, as with 1.17, 1.33, 1.83 and all larger values tried up to 3 mm.
- NOT RUN: which of the calls refuses (`fillet` or one of the two `delete_face`), and a smaller input.
- Found on the PC: 1.8, 1.82 and 1.85 mm are refused too, with other words: "faces 98, 99, 119, 120, 132, 133 do not meet
  in a corner near 19.158 -26.369 0.601". 1.9, 1.95 and thirteen values up to 2.95 mm work, and so do twenty mixtures
  with other numbers of lobes, bevels and thicknesses.
- The design's setting starts at 2.0 mm.
