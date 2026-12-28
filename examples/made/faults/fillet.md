# Faults found while the designs of `fillet` were made

## The rim of a round bar with two flat sides is refused for most radii

Smallest input: a cylinder of radius 15 and height 30, cut to the width 18 by two planes at x = -9 and x = 9. First the four upright edges between plane and cylinder are rounded with g, then the upper rim (eight edges: two lines, two arcs of 15, four arcs of g, all going on into each other) with t.

| g in mm | t = 0.3 | t = 2 |
| --- | --- | --- |
| 1.5 and 3 | made | made |
| 0.5, 0.7, 1, 2, 2.5, 3.5, 4 | refused | refused |

What came out: "bevels or roundings on edges that go on into each other, of different sizes or with a bend at an arc is not written yet". All edges have the same size, and the chain has no bend: the arcs touch each other. So it should be made for every g, as it is for 1.5 and 3. It looks as if the last digits of the places where the arcs meet decide.

The dial has a grip with flat sides and square corners instead.

## A part of a closed rounding along an ellipse gives a STEP file that OpenCascade does not take

Smallest input: an oval pocket (an ellipse with the radii 54 and 36 mm around the origin, 25 mm deep) whose floor is rounded with 12 mm and its rim with 2 mm, less everything with y < 0. The closed spline surfaces of both roundings begin at (-42.00, 0.15) and at (20.36, 35.41), so in the part that is left.

What came out: the body in the kernel is sound and has exactly half of the volume of the whole one. From the STEP file that `io::step` writes, OpenCascade reads these two faces in pieces, calls some of them invalid and gives them negative areas (-4.5 mm2 and -164.3 mm2). With the cut at y = -6 the volume is wrong, too: 291666.93 mm3 for both dishes instead of 246880.55. The writer should divide such a face where its surface begins, or write a surface that begins outside of the face. The half with y < 0 holds neither of the two places and is read well.

It makes no difference where the ellipse of the sketch begins. The soap dish shows its front half, turned around.

## The rounding of a whole rim can end as `Broken`

Smallest input: the convex prism with the corners (-1, -11), (11, -10), (14, 2), (1, 12), (-9, 10), (-23, 7) and (-7, -10), 10.144685735595164 mm high, and its whole upper rim with the radius 3.7707918923700063. Every side is long enough for it.

What came out: `Broken`, "a side of a tool that stands in the air is part of the result". A `Broken` says that a check of the kernel failed, so this is not a refusal, but the rounding should be made. No wrong body comes out. Of about 4,600 such rims with random corners and radii 30 end like this: 21 with this text, and 9 with "the volume is not between".

Found by the review of December 2026, not by a design. Nothing was repaired.
