# Faults met while writing the designs of `trim_surface`

Trim and untrim themselves did what they should. Two things beside them:

## Trimming a whole ball of surface takes long

Input: the skin of `sphere` of radius 130 cut with `surface::trim` by one tilted `Cutter::Plane`. Came out: the right area
after 1.8 s (12 s before); a second and a third trim of the piece took 1.2 and 0.8 s (9 to 19 s before). The piece has some
300 000 triangles, because a facet stays within 0.002 mm of its ball. Should be: under a second each, as on a cylinder.

## Dividing a face into triangles can go on without end (`body/src/faces/net.rs`, `refine`)

- Smallest input: `a_ball_bites_into_a_ring` in `kernel/feature/tests/surface/trimmed.rs`, when `Vec3::length` and `Vec2::length` in `kernel/num/src/vector.rs` take the root of the sum of the squares instead of `hypot`. Only last digits differ.
- What came out: each pass divides very few triangles and looks at all of them again; it was stopped after more than ten minutes. The bound of four million triangles is out of reach that way.
- What should have: the two pieces, as with `hypot` within two seconds, or an error after a largest number of passes. So the test passes by luck of the last digits, and another body could meet it.
