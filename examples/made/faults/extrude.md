# Faults of the kernel found with `extrude`

## The STEP file of a cut elliptical wall is wrong (`io::step`)

Smallest input: an ellipse in the plane x, y, half axes 92 along x and 72 along y, walked from 0 to a full turn, `extrude` from 0 to 8, taper 0 (the same with -0.6 rad on the way up). `body::cut` takes away everything with y < -35. `io::step::model` and `write` of the rest, no notes.

- What came out: OpenCascade calls the wall of the ellipse not valid (a face with the area -1775 mm²) and measures 21361 mm³ for the solid.
- What should have: 132651.7755 mm³, as `body::measure` says. The body itself is right.
- Cause, as far as seen from outside: the rest of the wall runs across the place where the closed spline surface begins and ends (x = 92, y = 0). With the same ellipse given by a frame turned by a quarter (half axes 72 and 92, x of the frame along -y) that place lies in the part that is cut away, and OpenCascade measures the kernel's volume. Cut at y = 2, which leaves the seam out as well, it is right too.

`sandcastle.rs` gives the ellipse of its hill by such a turned frame, and in `cafe_sign.rs` the ellipse begins inside a notch.

## No fault of the kernel: OpenCascade measures a whole elliptical wall wrong

The board of `cafe_sign.rs` before its notches, half axes 100 and 62, 8 mm thick, is pi * 100 * 62 * 8 = 155822.9956 mm³. The kernel says the same. OpenCascade 7 says 157066.59 for the whole solid, and 155823.05 as the sum of its four quarters. So the board and the rim have notches, where the hooks go in, and the saucer is half an ellipse: walls that do not run around in one piece are measured right.
