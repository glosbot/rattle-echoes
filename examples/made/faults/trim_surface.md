# Faults met while writing the designs of `trim_surface`

Trim and untrim themselves did what they should. Two things beside them:

## The STEP file of a ring with round bars measures wrong

Input: `body::join` of `torus` (axis z at (0, 0, 330), radius 110, tube 5), a cylinder of radius 16 from z = 326 to 334 on
that axis, and three `cone` rods of radius 3 from 10 mm beside the axis to the middle of the tube, with two more round
pieces on the axis. A smaller input was NOT RUN.

Came out: the STEP file holds a valid solid of 72570.84 mm³ (OpenCascade, adaptive to 1e-7). The kernel says 72682.15 mm³.
Should be: the same within 1e-4. The design uses a flat ring and flat bars instead.

## Trimming a whole ball of surface takes long

Input: the skin of `sphere` of radius 130 cut with `surface::trim` by one tilted `Cutter::Plane`. Came out: the right area
after about 12 s; each further trim of the piece took 9 to 19 s, 78 s in all for five. Should be: well under a second
each, as on a cylinder. So no design here is cut from a ball.
