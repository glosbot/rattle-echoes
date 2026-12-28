# Faults of the kernel seen while writing the designs of `surface_edit`

## Thickening a narrow strip of a curved spline surface takes minutes and then fails

Input: a `SplineSurface` of degree 3 x 3 with 4 x 4 points and the knots `0 0 0 0 1 1 1 1` in both directions. With i
along u and j along v, point (i, j) is `(26.2 + (leech[j] - 26.2) i / 3, 24 full[j] out[i], height[j])`, where
`height = [66, 150, 236, 318]`, `leech = [-116, -112, -74, 6]`, `full = [0, 1, 0.8, 0.2]`, `out = [0, 1, 0.75, 0]`.

1. `strip = surface.piece((0.0, 1.0), (0.192, 0.208))`
2. a sheet: `stitch_pieces(shapes, &[Piece::whole(strip)?], 1e-6, false)` (made in a hundredth of a second)
3. `thicken(shapes, &sheet, 1.1, true)`

Came out, after 293 s of processor time (optimised build): `face 2, on a spline surface: its borders cross each other,
or the surface bends too much beside them (a limit of this program)`.

Should have: a solid 2.2 mm thick. The surface bends far less tightly than 1.1 mm, and `patches::offset` of the same
strip by 1 mm, within 0.001 mm, is done in under a hundredth of a second.

The design `dinghy` shows the pieces of its sail as surfaces without thickness instead.
