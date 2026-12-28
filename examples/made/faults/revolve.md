# Faults met while making the revolve designs

## STEP of an arc whose centre lies across the axis is read as the other part of the ring

A whole turn. `revolve`, outline: the arc with centre (-5, 0) and radius 10 from -60 to 60 degrees, closed along the axis
(a small lemon, the flame of a candle). The body is right: its area is 430.306 mm2 and Pappus gives its volume. The STEP
file is wrong: `make` says "other programs read 1 faces as another part of their surface", OpenCascade gets 1973.9209 mm2
for that face instead of 430.3060, and the judge says DIFFERS. The same with an apple (centre (10, 0), radius 24, arc up
to the axis) and, turned by half a turn, "no place for a seam". Splitting the arc into two pieces does not help.
The face has no edges, so nothing in the file says which part of the ring it is. OpenCascade takes the whole ring that
crosses itself: its area is that of the lemon and of the apple together. Two faces of half a turn, with the arc as their
edges, would say it. Expected: a STEP file that other programs read as the same body. Until then `fruit` shows whole
fruits only as what was there before, which is not in its STEP file.

Pieces of a lemon were read as the rest of the ring until `io::step` knew that u and v turn against the normal of a ring
across its axis (`is_across`). Now OpenCascade reads them rightly, with their tips and without. With tips, `make` still
warns, for the reason below.

Pieces of an apple are read rightly. The warnings of `make` about them are wrong: in the tips, where all u are one
place, `io::step` lets the border jump by an unknown angle.

## `revolve_aslant` is very slow

One line from (48, 112) to (16, 168), 22 mm beside the axis, full turn, surface: `revolve_aslant` takes 28.7 s and makes
528 000 triangles (-O3). A solid ring of four lines with 58 mm radius took about 70 s. Expected: well below a second, as
`revolve`. The lamp shade of `desk` is therefore small (lines at 28 and 10 mm).

## Measuring a turned spline takes long

The glass wall of a carafe of 260 mm, made of splines, turned by 260 degrees: 1.2 million triangles, `measure` takes
33 s. A spline of four points with 30 mm radius already has 105 000 triangles (3 s). `revolve` itself takes under a
second. Expected: a second or less. The carafe therefore uses arcs, and one spline only for the bottom.
