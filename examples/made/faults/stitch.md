# Faults met while writing the designs of stitch

## thicken refuses an open tray with leaning walls

Smallest input: five flat sheets, sewn with `stitch` to one open surface body, then `thicken(shapes, &skin, 2.0, false)`.
Floor: (0, -80, 150) (260, -80, 150) (260, 80, 150) (0, 80, 150). Top corners of the four walls, 120 mm higher:
(-36, -140, 270) (338, -140, 270) (338, 140, 270) (-36, 140, 270).

Came out: `face 1 (flat, around (141.13, -111.8, 213.6)) moved with a free border that comes to a sharp edge at a slant,
at (338, -140, 270) is not written yet (package feature)`.

Should come out: a solid of 2 mm sheet, as the operation `thicken` promises for open sheets with sharp folds.

The design `stitch_barrow` shows the sewn surface body itself instead.

## thicken refuses a polyhedron with faces taken out

Smallest input: the 32 flat faces of a truncated icosahedron with sides of 40 mm, sewn closed; `unstitch` of one face
(or more); `thicken(shapes, &rest, 1.5, false)`.

Came out: `face 13 (flat, around (-52.36, -52.36, 52.36)) moved with a free border that comes to a sharp edge at a slant,
at (-40, -84.72, 32.36) is not written yet (package feature)`.

Should come out: a solid shell of 1.5 mm with the holes of the panes taken out.

The design `stitch_lantern` shows the rest as the surface body that `unstitch` gives.
