# Screw boss: what the kernel refuses

## A rounded foot that reaches an opening beside it

- Smallest input: a plate from (-20, -20, 0) to (20, 20, 2) with a round hole of radius 3.4 through it around (7, 0).
  A boss with its upper end at (0, 0, 9): `Boss { foot: 1.0, ..Boss::new(7.0) }`.
- What came out: "a bevel or rounding that runs into something on a face beside it is not written yet (package feature)".
- What should have come out: the boss with its foot rounded; the rounding runs out over the edge of the opening.
- Without the foot the same boss is made.
- The designs keep their bosses clear of openings.

## No counterbore for M2.5

`for_screw` with a socket head refuses "M2.5", because its tables of heads begin at M3. This is as said, not a wrong
body. The remote control uses M3.
