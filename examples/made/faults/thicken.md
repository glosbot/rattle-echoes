# Faults of the kernel that the designs of `thicken` met

## Open spline sheets do not become solids

The smallest input: one bicubic face of 20 x 20 mm, open on all four sides.

```rust
let bowl = SplineSurface::near_function((-1.0, 1.0), (-1.0, 1.0), [1, 1], |u, v| {
    Vec3::new(10.0 * u, 10.0 * v, -2.0 * (u * u + v * v))
})?;
let sheet = stitch_pieces(&mut shapes, &[Piece::whole(bowl)?], 1e-6, false)?.bodies.swap_remove(0);
thicken(&mut shapes, &sheet, 1.0, false)
```

- Came out: nothing within 25 s (a larger one of 80 x 80 mm: nothing within 60 s). With 10 x 10 mm and a height factor of 1 it ends
  after 16 s with "face 3, on a spline surface: its borders cross each other, or the surface bends too much beside them".
- Should have: a solid. `offset` of the same sheet takes less than a second, and `offset`, four narrow rims through points
  on both borders and `surface::stitch` give the closed solid with the volume of Steiner's formula in less than a second.
- Where: a sample of the stack shows `area2d::triangulate::ties::find_view` below `tie_holes`, called again and again.
  `offset`, which needs the skins alone, is quick, so the narrow rims are what does not end (not proved).

Way round: `surfaces::patch::plate` makes the solid from the sheet, its `offset` and such rims.

## An open sheet of flat faces with a border that comes to a sharp edge at a slant is refused

Seen with the Miura fold of `surfaces/thicken/folded_wing.rs`: 6 by 3 parallelograms (sides 26 and 44 mm, angle
76 degrees, folded by 40 degrees), with one end cut by a plane that is not square to the creases there.

- Came out: "face 5 (flat, around (33.32, 89.78, 7.43)) moved with a free border that comes to a sharp edge at a slant,
  at (45.51, 98.62, 0) is not written yet". The documentation of `offset` names this as missing.
- Should have: a solid, with the two rims of that side meeting in one more edge.

Way round: cut both ends of the sheet square to their creases. A smaller input was NOT RUN.
