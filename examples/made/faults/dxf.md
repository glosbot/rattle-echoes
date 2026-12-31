# Faults of the kernel met while making the designs of `dxf`

## extrude says that a clockwise outline crosses itself

Smallest input: a regular hexagon in the plane x, y, its corners in clockwise order, as the only border of an `Extrude`
from 0 to 5. The same with one closed spline (`Spline::through_closed`) through such points.

Came out: "the outline crosses itself by inf mm" (`feature`, `outline.rs`). Counter-clockwise both are right.
Expected: an error that says that the outer border runs clockwise.
The designs draw every outer border counter-clockwise.

## A thin round pipe along a long closed spline is slow

Seen once, not measured again: a `pipe` of 3 mm along a closed spline of about 1.2 m took 3.5 s and made 763 000
triangles. The sheets of the designs therefore show their lines as flat strips.
