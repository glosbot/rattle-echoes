# Faults found while the designs of `section_curve` were made

## Sheets raised from areas with arcs of ellipses give a STEP file that OpenCascade calls invalid

Smallest input tried: `Sections::at` through four round cones joined and cut flat at z = 0, three of them leaning by 20 to 30 degrees, so that the areas are bounded by arcs of ellipses and circles; each area raised by 4 mm with `extrude`.

What came out: sound bodies in the kernel. In the STEP file the walls above the ellipses are spline surfaces, OpenCascade calls them invalid and 7 of 11 solids with them, and it measures 245224 mm3 where the kernel says 296811. The volcano has upright cones now.

## A cut across the bow of a hull does not close (`body::section`)

Smallest input seen: the hull of `a_hull` in `kernel/feature/tests/loft_faults/splines.rs`, a smooth loft through five frames and an edge, cut by the plane x = 100.2443, just behind the foot of its stem.

- What came out: `the border of a section does not close at (100.2443, 0, -3.9101)`.
- What should have: one closed border, as from the planes through and between the frames, which work.

## A cut in the plane of an end of a loft (`body::section`)

Smallest input seen: the loft through four wavy splines of `through_four_wavy_splines` in the same file, cut by the plane z = 36 in which its upper end lies.

- What came out: `a section cannot follow surface 0 at (-11.8372, 2.3252, 36.0000)`.
- What should have: the border of the end, or an empty section; which of them should be said in the comment of `section`.

Whether both were there before the work on `loft-faults` was not tried.
## A loft through four wavy closed splines is very slow

Smallest input tried: four closed splines through 10 points each, in the planes z = 0, 10, 23 and 36, about 56, 37, 23 and 14 mm in mean radius, `loft` with `solid: true`, no rails.

What came out: the body, after about 57 s on this computer. Nine level sections of it took another 10 s, five wires along their borders 5 s, and the whole design did not end within 300 s. What should have come out: the same in a few seconds.

The volcano is made of round cones instead, joined and cut flat below: 5 s for everything.
