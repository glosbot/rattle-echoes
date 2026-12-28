# Faults found while the designs of `section_curve` were made

## A loft through four wavy closed splines is very slow

Smallest input tried: four closed splines through 10 points each, in the planes z = 0, 10, 23 and 36, about 56, 37, 23 and 14 mm in mean radius, `loft` with `solid: true`, no rails.

What came out: the body, after about 57 s on this computer. Nine level sections of it took another 10 s, five wires along their borders 5 s, and the whole design did not end within 300 s. What should have come out: the same in a few seconds.

The volcano is made of round cones instead, joined and cut flat below: 5 s for everything.

## Sheets raised from areas with arcs of ellipses give a STEP file that OpenCascade calls invalid

Smallest input tried: `Sections::at` through four round cones joined and cut flat at z = 0, three of them leaning by 20 to 30 degrees, so that the areas are bounded by arcs of ellipses and circles; each area raised by 4 mm with `extrude`.

What came out: sound bodies in the kernel. In the STEP file the walls above the ellipses are spline surfaces, OpenCascade calls them invalid and 7 of 11 solids with them, and it measures 245224 mm3 where the kernel says 296811. The volcano has upright cones now.
