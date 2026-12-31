# inspect: weak spots and known shapes of a body

Looks at a finished body, whether it was made here or read from a file. Lengths in millimetres, angles in radians.

```rust
let topology = body::topology(&shapes, &body)?;
let subject = Subject::new(&shapes, &body, &topology)?;
for meet in subject.ray(origin, Vec3::Z)? { /* every place on the way, in order */ }
let thinnest = subject.thinnest(Walls::Ball, 2.0, Subject::TURN, 3, 10.0)?;
let holes = subject.holes()?;
```

A `Subject` holds a body prepared for many questions. All answers lie on the exact surfaces and edges; the triangles only help to find them.

| Question | What to call |
| --- | --- |
| What does a ray meet, in which order? | `ray`, `ray_between`; `curve` for any curve; `first` for the first place only; `beside_ray` for edges and corners near it |
| What is nearest to a point? | `nearest` |
| How thick is the wall here, where is it thinnest? How wide is a gap? | `wall`, `thinnest`, `gap`, `narrowest_gaps`, by a ray or by a ball (`Walls`) |
| How does a face lean to a pull, what hangs over? | `Spot::slant`, `Spot::overhang`, `drop` |
| What does a mould or a round cutter reach? | `is_seen`, `is_reached` |
| How does a face bend? | `bend`: both main bends with their directions, `gauss`, `mean`, `convex_radius`, `hollow_radius` |
| How do two faces go on into each other? | `border`, `seam`, `seams`: gap, kink, jump of the bend, and a `Level`; `Stripes` for a mirrored striped room |
| How deep is a place below the hull? | `hull` |
| How far is a body from another, or from a scan? | `away`, `away_from`, `away_from_mesh`, `away_of` |
| Any value all over a body | `map` for numbers and areas, `climb` for the exact extreme place, `bands` and `sorted` for pieces of the skin in colours |
| Does a body keep the limits of a customer? | `weak_spots` with `Limits::CARS` or `Limits::OWN`; `weak_spots_exact` for the faces of a STEP file before anything is mended |
| Which are the smallest faces, shortest edges, open borders? | `smallest_faces`, `shortest_edges`, `narrowest_faces`, `free_borders`, `free_borders_of_mesh`, `edge_angles`, `almost_smooth` |
| Which holes, pockets, roundings, bevels, bosses and ribs has it? | `holes`, `pockets`, `roundings`, `bevels`, `bosses`, `ribs`, all of them with `features`; `hole_groups`, `aligned` |

## What it cannot do

- A map is read in places: what is smaller than their spacing can be missed. `climb` and `thinnest` go on from the best places to the exact one near them, not to one that no place was near.
- `ray`: walls closer together than 0.00002 mm end in a `Limit`. A `curve` that is not straight and goes through the tip of a cone or the pole of a ball may end in a `Limit`, as may a line through a point where a spline surface has no direction. `first` gives a zero normal in the tip of a cone.
- `is_reached` knows a straight round bar with a ball at its end, no holder and no flat cutter.
- Recognising works on flat, round, conical and ring-shaped faces. A hole with another wall, a pocket without a flat floor and a cut thread are not named; their faces stand in `Features::plain`.
- `weak_spots` looks for faces on each other at up to 400 places of each face; two that only touch in a spot smaller than that can be missed. `weak_spots_exact` knows no areas, so it finds no slivers.
