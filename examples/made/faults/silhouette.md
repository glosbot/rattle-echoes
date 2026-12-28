# silhouette: what the kernel got wrong

Lengths in millimetres. Each was met while building the designs; none was cut down further.

## A joined body is refused with "the topology does not belong to this body"

Raised by `silhouette`, with `topology` taken just before from the same body.

1. In the x-z plane: an outline from (0,0) to (20,0), a spline through (20,0), (30,27), (21.6,55), (12,79), (19,100),
   then back over (0,100). Turned fully about z. A bore of radius 11 from z = 86 on the axis is cut away.
2. Two pipes of diameter 6, each along a spline through (9,81), (27,83), (34,70), (16.5,54) and the same mirrored in x,
   joined to it.
3. `silhouette(.., Look::From(-140, -200, 0))`.

Came out: "the topology does not belong to this body". Should be: the lines. Without the two pipes it works.

## A shadow is refused with "a border of a flat area is open"

- The wheel of `handwheel.rs` (resting at z = 0) with 5 spokes, light along (cos 45 cos -75, cos 45 sin -75, -sin 45),
  in degrees, onto z = 0: "open, by 0.0000885 mm". With -65 instead of -75 it works.
- The vase of `vase.rs` with a belly radius of 26 (round belly of radius 22 about (4,20), neck arc from there over
  (12,80) to (19,100), two ring handles), light from (-140, -200, 0) onto y = 60: "open, by 0.00081 mm". From 28 on it
  works. So do 28 to 31.3, 35.3 and 36, but at 32, 32.67, 33.33, 34 and 34.67 it is open again, by 0.00015 to
  0.00064 mm.

Should be: the areas. The handwheel's settings stop before such values; the vase has one size of belly, 30 mm.

## The STEP file of a ball whose seam runs through a hole

`sphere(radius 19)`, a rod of radius 11 along x through it from -44 to 44, joined. OpenCascade reads the STEP file
with the cap on the +x side as an extra face: area 14849 mm2 instead of the kernel's 14012 mm2 (the volume agrees).
Should be: the same faces. The design turns the ball about the x axis instead, so that the rods go in at its poles.

## A shadow raised to a plate is not valid for OpenCascade

The shadows of `handwheel.rs` and of the vase in `vase.rs`, extruded by 0.8 and 0.6 mm: the handwheel's plate is not
valid (volume 724 instead of 4865 mm3), and measuring the vase's plate ends with Standard_OutOfRange. The kernel's own
measures agree with the areas of `shadow`. Should be: valid solids. The designs show these shadows as flat faces.

## Shadows that are refused when round spokes barely end inside a ring

A ring of radius 46 and section radius 6, a hub and 5 spokes of radius 4 that end at radius 41.5 or 41.2 (axis of the
ring along y, the wheel resting at z = 0.8). `shadow` onto z = 0 gives "a border of a flat area is open", by 0.0032 and
0.00023 mm, for every direction of light that was tried. With spokes ending at radius 46 it works.

## A join that fails for flat spokes in a ring

The same ring and hub, with 5 spokes whose section is a rectangle of 8 x 6.4 with corners rounded by 3, from radius 9
to 46, all in one `join`: "the edge from point 62013 to point 62012 is used more than once" (326732 triangles in one of
the two bodies). Should be: one solid.

## OpenCascade measures round spokes in a ring less exactly (no fault of the kernel found)

The same ring with round spokes to radius 46: OpenCascade says 48926 mm3 for the whole solid, the kernel 48990.82 mm3.
Cut into 8, 24 and 60 pairs of slabs by OpenCascade itself the pieces add up to 48990.816 mm3, which is the kernel's
number. The design has a rim that is flat inside, so the spokes meet a cylinder there (judged NEAR).

## The STEP file of a ring whose centre circle has a negative radius

An outline with an arc from (20,0) through (30,28) to (21.6,55), so that the centre of its circle lies beyond the
axis, turned about z. The STEP writer notes: "other programs read 1 faces as another part of their surface ... the body
has 48361 mm2 for them instead of 19840 mm2". Should be: the same face. The design uses a circle with its centre on the
near side of the axis.
