# Curves at a distance

## Flat end of a straight spline is refused

Smallest input seen: a fitted spline through (0, -22), (0, -11), (0, 11), (0, 22), all on one straight line, and
`outline_around` with 4.5 mm to both sides, round corners and flat ends.

Came out: `sketch::offset where the flat end of a curve cuts through a place in which the curve bends more sharply than
the distance is not written yet`.

Should be: a rectangle of 9 x 44 mm. The spline has no bend at all.

The marble board therefore does not let its lanes be straight: the setting for how far they wind starts at 1.5 mm.
