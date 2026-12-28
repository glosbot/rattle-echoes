# Join, cut, intersect: faults of the kernel

## cut_sheet refuses two half barrels of one radius

- In: a half cylinder surface of radius 45 around the x axis (arc from 0 to 180 degrees extruded from -45 to 45), moved up
  by 40. The tool is a solid cylinder of radius 45 around the y axis, from -48 to 48 at the height 40.
- Out: `cut_sheet` is refused with "partition: a line cannot become a side of the triangles in its face".
- Should be: two pieces, what lies outside of the solid cylinder. The two cylinders cross in two ellipses that meet
  at the crown.
- In the design `vaults` the cylinder is replaced by solid wedges with the same crossing ellipses.

## join_sheets gives bodies of no area

- In: the four pieces that `cut_sheet` leaves of the two half cylinders above, cut with the wedges, joined with
  `join_sheets`.
- Out: the vault and four more bodies at the corners where the arches start, with an area of about 1e-20 mm² or none
  that can be measured at all.
- Should be: one body.
- The design `vaults` leaves these bodies out.

## cut_sheet with a round rod through a half barrel is very slow

- In: the half cylinder surface above, cut with the wedge and with two upright solid cylinders of radius 9 at x = 27 and
  x = -27, from the height 40 up to 90.
- Out: no result after 300 s.
- Should be: a surface with two round openings within seconds.
- The design `vaults` cuts square openings instead.
