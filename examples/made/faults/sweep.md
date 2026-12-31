# Faults found with sweep

## STEP: a swept ring cut lengthwise writes an invalid face

The horn's tube (a ring of two circles carried along a spline while it grows) cut in half by a box along the plane of the
path. When the circles begin in the half that is kept, the STEP file has two faces that OpenCascade calls invalid, and it
measures 47.5 mm³ beside the kernel's 85.2 mm³. Expected: the same body. The design lets the circles begin in the half
that is cut away. (The same kind of fault as for extrude with a closed curve.)

## STEP: a ring with a turning square is written as an invalid solid

A square of 10 mm swept around a whole circle of radius 27 mm with a twist of 90 degrees: OpenCascade reads a solid that
is not valid and measures 8293 mm³ and half the area, the kernel says 16965 mm³. Expected: the same body. With a thin
slit cut where the circle begins the file is right; the design shows the ring so.
## Very slow: a corner between an arc and a line, on parts of some size

A tube of 60 mm (wall 4 mm) swept along an arc of 270 degrees and radius 140 mm, then a line that leaves it at a corner
(32 degrees upwards): `sweep_by` needs 86 s (46 s as a full rod). With a line that goes on without a corner: 18 s. Two
lines with a corner: 0.4 s. Expected: about a second. The same tube at a tenth of the size needs 5 s. The stair is
therefore a model at one to ten, and its curl ends in a short level line before the corner.

## Very slow: measuring a tapered octagon around a kink into an arc

A regular octagon of 9 mm that shrinks to half along a line of 90 mm and then, at a kink of 45 degrees, an arc of radius
22 mm and 117 degrees: `sweep` returns, but `body::examine` of the body had not finished after 100 s. The same mast with
a line instead of the arc is measured at once. Expected: about a second.

## Slow: a corner of a circle tube turned by the rounded setting

The stair's rail (270 degree curl, then lines, 60 mm tube at full size) with `PathCorners::Rounded` did not finish within
240 s of processor time. With only lines, rounded corners take under a second, so the stair shows them on the inner rail.

## Very slow: measuring that ring

`body::measure` of the same ring takes 20 s (12 s at half the size). Expected: a fraction of a second.

## Repaired on 25 December: a round bar along a knot of straight pieces that stands slantwise

A circle swept along twelve straight pieces (a knot on a grid of 3.5 mm, corners (3,-3,-1) (3,-3,1) (-1,-3,1)
(-1,3,1) (-1,3,-3) (1,3,-3) (1,-1,-3) (1,-1,3) (-3,-1,3) (-3,1,3) (-3,1,-1) (3,1,-1)), turned so that (1,1,1) looks
along (0.7,-1.6,1). With circles of 2.5 or 3.5 mm the body is wrong: at 2.5 mm the volume is 830.3 mm³ instead of area
times length, 824.7 mm³, and the STEP file has an invalid solid. With 3 or 4 mm it is right. No refusal. On the grid
itself all sizes are right, so the design sweeps the knot upright and turns the body afterwards.

The mesh was right; the edge in which two equal bars meet was followed along the other of its two ellipses, so the volume
and the STEP file were wrong. Test: five slants and four sizes against the formula, to a millionth.

## Refused now and then: a round rod whose arc ends in a corner outside of its plane

An arc around z in the plane z = 0, then a line that leaves its end at a corner. The wedge in the corner thins out to
nothing along a line, and there `body::join` breaks off or leaves a crumb. The sweep tries six orders in which the parts
are joined; of 600 random rods one is still refused, although it has room: seed 1282 of `corner_case` in
`kernel/feature/tests/sweep_faults/random.rs`, "the path leads the body through itself near (-12.344, -11.108, 6.736)".
Expected: the rod. It was never a wrong body.

## Tiny faces in the corner of a bar that shrinks on its way

The struts of `sweep_slide`: a square of 1.6 mm that shrinks to 1 mm goes round a corner. `limits.py` finds eight edges
from 0.005 mm and eight faces from 0.0026 mm there, where the walls of the two runs do not quite meet. The shape before
the changes to sweeps in December had the same ones. Expected: no face narrower than 0.01 mm.
