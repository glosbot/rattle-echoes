# Faults of the kernel found while writing the designs of `split_face`

## A sphere cannot be divided into eight gores whose lines lie at multiples of 45 degrees

Input: `sphere` of radius 30 mm; `split_face` with `FaceKnife::Sketch` on the front plane (two level lines at z = 27.8 and -27.8); then `split_face` of the belt with `FaceKnife::Sketch` on `Frame::WORLD`, four lines through the axis at 0, 45, 90 and 135 degrees. The same happens with `FaceKnife::Plane`, five planes through the axis at multiples of 36 degrees, there after two level planes.

Came out: refused, "the curve in which two faces divide each other here is not written yet (package sheet-booleans)".

Should be: a sphere with eight (ten) gores and two caps. Each knife is a plane through the axis, and each curve is a great circle.

With the radius 22 mm and the same lines turned by 0.12 rad it works; the design `beach_ball` does that.

## `split_silhouette` panics when the look runs exactly along the axis of a torus that carries two balls

Input: `torus` around the z axis with radii 18 and 4 mm, joined with two `sphere`s of 7 mm at x = -18 and 18; `split_silhouette` of all faces with `pull` = (0, 0, 1). The same with 28, 6 and 11 mm.

Came out: the program stops, `panicked at kernel/geom/src/spline/net.rs:136:9: a piece from 0 to 0`.

Should be: the ring and both balls divided along their equators, or a refusal with an error.

With the pull tilted by 50 degrees it works, but takes about 19 s. The design `dumbbell` therefore uses a straight bar between the balls.
