# Faults of the kernel met while making the designs of `nurbs_edit`

## thicken refuses many free-form spline surfaces

`feature::thicken` on the facet sheet of a spline surface of degree 3 (5 x 5 points, knots 0 0 0 0 .5 1 1 1 1 both ways)
whose middle row lies 5 mm below and whose rows beside it lie 3 mm above a smooth arch (x = share * half width with
shares -1, -.62, 0, .62, 1; rows at y 0, 22, 55, 90, 122 with half widths 46, 58, 64, 68, 72 and middle heights 14, 24,
29, 33, 38, edges 10 to 20 mm lower), 2 mm thick.

Came out: "an edge beside one that is not smooth, near (0, -0.83, 14.82) is not written yet (package feature)"; turned
with `reversed_u`: "straight lines across an edge that is not smooth, near (0, 122, 37) ...". The edges are smooth.
Expected: a solid. The same surface without the dip and ridges thickens, and so does one Bezier patch with an even arch.
With gentler data it still depended on where the surface was cut (nose cut at v = 0.2 or 0.05 refused, 0.12 not).

The design `bonnet` therefore shows the Bezier patches as surface bodies, without thickness.

## A pipe along a closed spline with a corner at its seam writes an invalid solid

`feature::pipe` (round, 1.5 mm, `PathCorners::Cut`) along one closed spline whose start and end meet with a corner (the
wing section of the design `wing`, chord 180 mm, degree 3 or 5). The kernel says it is sound; OpenCascade reads the STEP
file and says "not valid", and its volume is smaller by the whole wire. Expected: a valid solid or an error.
The design ends the wire a little before the corner.

This is a fault of `body::topology`, not of the STEP writer. The wire meets itself in the plane of its corner, and there the
same spline surface is on both sides of the edge. `topology` lists edges only between different surfaces, or where a face
ends, so half of the circle at each end of the tube is missing: its one border is the outer half of the first end and the
outer half of the last one, and jumps from one to the other.

Smallest input (`wing_wire` in `kernel/io/tests/write/across.rs`): `feature::pipe`, round, 1.5 mm, `PathCorners::Cut`, along
one closed spline of degree 3 with the points (90,0) (40,14) (-50,18) (-90,0) (-50,-8) (40,-3) (90,0), all at z = 0, and the
knots 0 0 0 0 .25 .5 .75 1 1 1 1.

Came out: 600.842 mm3 and 1602.154 mm2 in the kernel, which is right (the way is 340.023 mm long). In the file, which is
valid by now, OpenCascade finds 2629.7 mm3 and 793 mm2. Should be: the whole circle at the corner as an edge, with the same
face on both sides. Since 25 December the writer says so in `Made::notes` ("other programs read 1 faces as another part of
their surface"); that note goes away when the edge is there.
