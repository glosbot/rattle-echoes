# Faults of the kernel that the designs of `convert_shape` met

## `thicken` refuses one spline or Bezier patch of a round wall

The smallest input: a quarter of the wall of a rod with radius 5 and height 12, as a spline.

```rust
let quarters = divided(&exact(&shapes, &rod)?, Division::Closed(4))?.body;
let mut sheet = splines(&quarters)?;
sheet.faces = vec![sheet.faces[1].clone()];
sheet.solid = false;
sheet.shells = vec![exact::Shell { closed: false, faces: vec![0] }];
let sheet = body(&mut shapes, &sheet)?;
thicken(&mut shapes, &sheet, -0.5, false)
```

- Came out: "face 2, on a plane: its borders lie the wrong way round", or for other patches (balls, cones, rings) "its borders
  cross each other, or the surface bends too much beside them".
- Should have: a plate of 44.7677 mm³, as the same quarter gives on a cylinder.
- Where: `feature`, the narrow rims of `thicken`; the cause is NOT RUN. The sheets themselves are sound.
- `pawn.rs` goes around it: `recognised` puts the patches on their simple surfaces before they get a thickness.

## A cut leaves a wall without height

The smallest input: a cone from radius 17 at z = 5.5 to radius 11 at z = 7.5, joined with a rod of radius 11 from z = 5.6 to 20, cut by
the ring around z with its middle at z = 22.905963573337228, radii 25.27081940103673 and 21. The ring goes through the circle of radius
11 at z = 7.5, within the rounding.

- Came out: a body with a cylinder face between two circles that are both at z = 7.5.
- Should have: no such face; ring and cone share one circle.
- Where: `body`, `cut`. `beziers` refuses the body and names the face: "a piece of a surface needs a rising range".
