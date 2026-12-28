# Faults met while writing the designs of surface_through

## thicken refuses one spline face

- Input: `through_grid` of 13 x 5 points (the deck of `deck.rs`: x from -100 to 100, width 56, nose 14, tail 10,
  hollow 3.5), made a body with `stitch_pieces([Piece::whole(surface)])`, then `thicken` by -4 mm.
- Came out: refused, "straight lines across an edge that is not smooth, near (0, -28, 3.5) is not written yet".
- Should have: a solid 4 mm thick.

## thicken of a closed spline skin does not end

- Input: the skin of `bottle.rs`, a grid of 10 rings with 20 points each, closed around, `thicken` by 1.2 mm.
- Came out: nothing after 11 minutes; it was stopped.
- Should have: a solid within seconds, or a refusal.

All designs close their solids with a second surface and ruled walls instead.

## OpenCascade measures the uncut free bodies wrong: egg tray, mask and mouse

No fault of the kernel was found. The same STEP bodies, cut into 60 x 2 slabs by OpenCascade itself and measured in the
way of the judge (volumes in mm³; areas were not compared in slabs):

| Body | Kernel | OpenCascade, in slabs |
| --- | --- | --- |
| egg tray | 34848.000000 (the formula says the same) | 34847.933663; 34847.50 and 34847.83 with 8 and 24 |
| mask | 10685.284395 | 10685.284394 |
| mouse, palm rest | 9270.671675 | 9270.603665; 9270.15 and 9270.50 with 8 and 24 |
| mouse, buttons | 6116.873293 | 6116.873293 |

Measured once more on 25 December 2026 with `pieces.py`, which cuts along all three axes and measures all pieces in one
call. Mask, mouse, deck and bottle are EQUAL. The whole egg tray design, with its eggs:

| Pieces for each axis | Volume in mm³ | Against the kernel's 92069.229840 | Area against the kernel's 64468.131383 mm² |
| --- | --- | --- | --- |
| 1 | 92457.755984 | +4.2e-3 | +1.4e-4 |
| 5 | 92069.229820 | -2.1e-10 | -6.9e-10 |
| 12 | 92069.230363 | +5.7e-9 | -3.6e-10 |
| 20 | 92069.229984 | +1.6e-9 | -1.7e-9 |

So the kernel is right here too. The quick judge still says DIFFERS for the tray, because it cuts only as far as two of
its ways agree, and `made/surface_through.txt` therefore has no line of the judge for it.
