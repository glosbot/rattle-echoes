# Faults of the kernel met while making the designs of `sketch_project`

## pipe refuses an ellipse that runs backwards and is longer than one turn by the last digits

`feature::pipe` along one `Segment` of `Curve::Ellipse { frame: Frame::WORLD, major: 8.0, minor: 7.0 }` with
`start: 1.276272015520854` and `end: -5.0069132916587336`; section round, size 0.8, no wall, corners cut, part 1.
Start and end are 6.283185307179588 apart, which is 2 more in the last digit than a turn.

Came out: "the way of the outline: the knots do not rise" (`feature/src/skin/walk.rs`).
Expected: the ring, as for the same ellipse forwards, and as with `end = start - TAU`. 1600 other whole circles and ellipses,
half of them backwards, came out right.

Projected circles and ellipses that are whole now go around by `TAU` as it is written, so the designs do not meet it any more.

## a loft refuses the skin of a wing section as too rough

The design `wing_ribs` with `let count = 10` in `section` (21 points in place of 17) and the skin at 2 mm: the loft of the nose, whose
inner border is the section moved inwards by `offset_areas`, ends with "an outline is too rough to be followed within
0.00001 mm (a limit of this program)". With the skin at 1.2 and 1.5 mm it is made. With 17 points, as the design has it, all go.
Nothing wrong comes out; the limit is named.
