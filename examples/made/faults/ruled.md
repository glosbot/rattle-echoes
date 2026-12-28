# Faults of the kernel that the designs of `ruled` met

## The round corner piece of a strip at an angle cannot be thickened

A flat rectangle of 150 x 70 mm, all four edges, `ruled` with `Lean::Angle(60°)`, length 36 mm, `Bend::Round`. Each corner gets a
quarter of a cone with its tip in the corner. One such face alone (`offset` of that face by 0), then `thicken` by 1.2 mm
behind it or in front of it, or `offset` of it by that distance.

- Came out: refused. Behind: "a wall behind which face 0 (a cone, around (-82.64, -42.64, 20.78)) vanishes: 1.2 mm is too much
  for it is not written yet". In front: "... and face 0 (...) no longer meet near (-75, -35, 0) is not written yet".
- Should have: a solid sector of a conical shell. The same strips with `Bend::Sharp` become solids at once.

Way round: `herb_box` shows these four corner pieces as surfaces without thickness.
