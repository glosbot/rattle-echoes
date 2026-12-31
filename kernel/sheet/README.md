# sheet: sheet metal

Bends flat sheet into flanges, hems and corners, and unfolds it again into its flat pattern.

Lengths in millimetres, angles in radians.

A `Sheet` is its flat pattern: flat panels and the strips between them that are bent. The folded solid is made from it with exact faces, so cutting in either state, folding and unfolding lose nothing.

```rust
let rule = Rule::new(1.5); // radius 1.5, K 0.44, reliefs and gaps as wide as the thickness
let plate = Sheet::flat(&rule, &Frame::WORLD, &[outline])?;
let edge = plate.edge_near(Vec3::new(60.0, 20.0, 0.0))?;
let bent = plate.flange(&edge, &Flange::new(20.0))?;
let solid = bent.body(&mut shapes)?;
let file = bent.flat_pattern()?.dxf("my program")?;
```

| What one wants | Call |
| --- | --- |
| Thickness, radius, K factor, DIN 6935, a bend table; reliefs; gaps | `Rule`, `Allowance`, `BendTable`, `Relief` |
| A plate from an outline, a sheet along an open line of lines and arcs | `Sheet::flat`, `Sheet::contour` |
| A flange at an edge: angle, height from three datums, four places of the bend, part of the edge, leaning sides, relief straight, round, pointed or torn | `flange`, `chain` for several bends in a row |
| Flanges at several edges with mitred, overlapping or open corners and a relief in the corner | `flanges`, `close_corner` |
| A hem: flat, open, rolled, teardrop, rope, double | `hem` |
| A bend along a line, a jog, a tab | `fold`, `jog`, `tab` |
| Two sheets joined by a bend | `joined_by_bend` |
| Cuts in the flat state, also across bends; punched holes, one by one and in rows | `cut`, `punch`, `rows` |
| Louvres, beads, domes, bridges, dimples, collars | `press` |
| Round and bevelled corners | `corners`, `round_corners`, `bevel_corners` |
| Rips in a thin-walled solid or in a sheet | `rip_edge`, `rip_face`, `rip_between`, `Sheet::rip` |
| Sheet metal from a solid of even thickness, with a radius for its sharp edges | `Sheet::from_solid`, `wall_thickness` |
| A sheet between two outlines, bent or in facets | `LoftedFlange` |
| The solid folded, flat, or half open | `body`, `flat_body`, `body_at` |
| The flat pattern with bend lines, angles and directions; marks and notches for the press brake; DXF with layers | `flat_pattern`, `notched`, `FlatPattern::marks`, `FlatPattern::dxf` |

What it refuses, with an error that says why: a flat pattern that would lie on itself, a folded sheet that runs into itself, a cut after which the sheet falls apart, a bend whose neutral layer lies outside of the sheet, a solid that closes in a ring.

Outlines and places farther than 1000 km from the origin are refused.

What it cannot do yet:

- Creases of louvres and other pressed forms stay sharp. The flat pattern shows only their borders.
- The outlines of a lofted flange consist of lines and arcs, lie in parallel planes and turn only one way. In facets, a sheet between a straight side and an arc has to lie outside of its outlines.
- A cut across a fold with a radius of 0 has to be square to its line.
- `from_solid` does not follow two bends without a flat part between them, and takes no solid with pressed forms.
- With a bend table or DIN 6935, a whole lofted flange gets the K factor of its tightest bend.

A cut across a bend becomes a spline that is right to 0.0000005 mm. A box with four corner reliefs that reach into the bends takes 0.03 s (square) to 0.09 s (round), a plate with twelve louvres 1.8 s, one with seventy round holes 0.8 s. Measured in `tests/speed.rs`.

Proofs: closed formulas in `tests/`, and the cases of two other programs in [`cases/judged`](../cases/judged), the files `sheet-metal-*`.
