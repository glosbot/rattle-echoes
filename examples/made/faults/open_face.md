# Faults met while writing the designs of `open_face`

Both are in `feature::loft`, not in `open_face`. They were met while building the square-to-round piece of
`src/faces/open_face/duct.rs`, which now keeps the common part of a tapered block and a cone instead.

The call, for both: `loft` with two sections and `rails: &[]`, `centre_line: None`, `closed: false`, `solid: true`.
The first section is a square of the given side, centred on the origin, at z = 0. The second is a circle of diameter d,
centred on the z axis, at z = h. All lengths are in mm. Seconds are of the named call alone (`Instant` around it),
built with Rattle without proofs, on a computer that other builds were using at the same time.

## (a) A rounded square to a circle is refused

Smallest input found: side 20, corner radius 0.5 (`draw::rounded_rectangle`), whole circle d 10 (`draw::circle`), h 10.

Message, after 0.002 s: `an outline is too rough to be followed within 0.00001 mm (a limit of this program)`

Should have come out: a solid with a flat bottom, a flat top and a skin between them, as for the inputs below that are
accepted.

| side | corner radius | d | h | circle | result |
| ---: | ---: | ---: | ---: | --- | --- |
| 20 | 0.2 | 10 | 10 | whole | refused |
| 20 | 0.5 | 10 | 10 | whole | refused |
| 40 | 1 | 20 | 10 | whole | refused |
| 60 | 2 | 20 | 10 | whole | refused |
| 80 | 2 | 20 | 10 | whole | refused |
| 100 | 2 | 20 | 10 | whole | refused |
| 130 | 2 | 80 | 90 | whole | refused |
| 130 | 14 | 80 | 30 | whole | refused |
| 130 | 14 | 80 | 90 | whole | refused |
| 130 | 14 | 80 | 90 | four quarter arcs | refused |
| 20 | 2 | 12 | 10 | whole | made, 1.4 s |
| 20 | 4 | 12 | 10 | whole | made, 1.6 s |
| 40 | 4 | 24 | 20 | whole | made, 5.0 s |
| 100 | 10 | 60 | 50 | whole | made, 8.5 s |

## (b) A sharp square to a circle is slow

Side 130 (`draw::rectangle`), h 90, circle d 80 as four quarter arcs from -135 degrees on: made, 6 faces,
938695.062861 mm3.

| call | seconds |
| --- | ---: |
| `loft` | 14.0 |
| `body::topology` of the result | 2.6 |
| `body::measure` of the result | 2.7 |

With a whole circle instead, `loft` takes 15.9 s. A whole design with this loft, its topology and measures took 24 s,
above the 20 s that a design may take.

Small inputs are slow, too: side 20, d 12, h 10 takes 3.4 s (whole circle) and 3.1 s (quarter arcs) for `loft` alone,
with 2430.577314 mm3.

Should have come out: the same body in well under a second, as other calls that make a body with six faces.
