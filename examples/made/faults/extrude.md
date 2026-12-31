# Faults of the kernel found with `extrude`

## No fault of the kernel: OpenCascade measures a whole elliptical wall wrong

The board of `cafe_sign.rs` before its notches, half axes 100 and 62, 8 mm thick, is pi * 100 * 62 * 8 = 155822.9956 mm³. The kernel says the same. OpenCascade 7 says 157066.59 for the whole solid, and 155823.05 as the sum of its four quarters. So the board and the rim have notches, where the hooks go in, and the saucer is half an ellipse: walls that do not run around in one piece are measured right.
