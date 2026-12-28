# Spline through points: what was slow

## STEP files with long edges along splines are very slow to read

Input: a closed spline through 14 points (about 200 by 120 mm) in a sketch, its area raised by 2 mm
(`CurveKind::Fitted { closed: true }`, `sketch::areas`, `feature::extrude`), written as STEP.

What comes out: the side face is the exact surface (degree 5, under 150 points), but the edges along it are written as
curves of degree 3 with thousands of points (up to 4500 per edge, `1e-7` tolerance). The file is 5 MB. OpenCascade needed
about 230 s only to read it, and more than 290 s to check one of the three prisms built on such outlines.

The same happens with `Spline::through_with` of degree 3: the ring between two closed curves through 16 points, raised by
3 mm, has edges of about 7000 points and OpenCascade needed about 200 s to read that one part.

What should come out: edges of an extruded or capped spline written as the spline itself (moved), with a few dozen points.

What the designs do about it: the instrument's back, sides and top are made in two halves, and the gunwale of the boat
in four pieces, so that each edge is short. Both are also how such things are made of wood.
