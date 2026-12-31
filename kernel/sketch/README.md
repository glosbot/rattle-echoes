# sketch

Curves in a plane, the areas between them, constraints and dimensions with a solver, and letters. Needs `num`, `geom`, `area2d` and `body`.

## What it holds

| | |
| --- | --- |
| `Drawing` | points and curves (lines, arcs, circles, ellipses, fitted and exact splines), with construction and reference marks |
| `areas` | the areas between the curves, what a program calls profiles |
| `areas_together` | what several of these areas cover together, with the curves whole again |
| `area_of_face` | a flat face of a body as an area, with its place in space |
| `upright` | which way the axes of a sketch run on a plane that was made |
| `chain`, `paths` | curves that hang together, in walking order: outlines and sweep paths |
| `project`, `project_along`, `project_curves`, `project_point` | an edge, any curves or a point on the plane of the sketch: straight onto it, along any direction or in light from a point |
| `project_edges`, `project_faces`, `project_body`, `project_corners` | parts of a body or all of it (`Model`), with the curves on which round and free faces turn away; `Lines::Sharp` leaves out the edges beside fillets |
| `project_outline`, `project_outline_of_faces` | the closed border around bodies or faces, with the holes through which light falls |
| `cut_body`, `cut_faces`, `cut_edges`, `cut_curves`, `cut_plane` | what the plane of the sketch cuts: curves of bodies, points of edges, the line of another plane |
| `include`, `include_edges`, `include_faces`, `include_body` | curves of a body as they lie in space |
| `Taken`, `Drawn` | the result of all of these: `Taken::draw` puts it into a drawing as reference curves, `Taken::within` cuts it off at the border of an area, `Drawn::follow` lets it follow when the body changes |
| `offset`, `offset_with`, `offset_both` | new curves at a distance, on one side or both, with sharp, round or cut corners |
| `outline_around` | the closed outline around curves: a slot with flat, round or square ends along any curve |
| `offset_areas` | areas that grow or shrink, with their holes |
| `medial_axis` | the middle line of an area: every place that is equally far from two parts of its border |
| `roof`, `Roof::solid` | the straight roof over an outline of lines, all sides equally steep, as lines and as a solid |
| `round_corner` | an arc in a corner |
| `face_trace`, `FaceTrace` | rules and sizes to the faces of a body, see [below](#to-a-face) |
| [`shapes`](src/shapes) | ready shapes: rectangles, polygons, slots, circles, arcs, pieces of ellipses, conics |
| [`shapes::touch`](src/shapes/touch) | all circles and lines that touch curves, go through points or have their centre on a curve, and the curves on which such centres lie |
| `ask` | how long a drawn curve of any kind is, its place nearest to a point, its place and direction after a length |
| [`edit`](src/edit) | trim, extend, break up, split, join, bevel a corner, copy, mirror, scale, rows and circles of copies that stay linked |
| `Drawing::trace` | draws the borders of a face as they are, for a sketch on it |
| `Drawing::erase`, `Drawing::has` | takes out a curve with its own points, or a point; tells what is still there |
| `Drawing::shift` | turns and shifts some of its curves and points together; what hangs on them follows |
| [`solver`](src/solver) | constraints and dimensions: moves the points until all hold |
| [`auto`](src/auto) | proposes constraints and dimensions with round numbers that fix a drawn sketch, each with its reason, and gives the solved sketch; `add_to` takes them over |
| [`letters`](src/letters) | texts in a box or along a path, as areas |

A drawing has its own plane z = 0. Its place in space is a `Frame` that the caller keeps. Curves name their points by number, so two curves that name the same point hang together there, also after the solver has moved it. No number is given twice: what was erased leaves an empty place, and whoever still asks for it gets an error.

## Example

A frame that is 5 mm wide: a rectangle, the same 5 mm further inside, and the areas between them.

```rust
use num::Vec3;
use sketch::{Curve, CurveKind, Drawing, areas, offset};

let mut drawing = Drawing::default();
let corners = [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]].map(|[x, y]| drawing.point(Vec3::new(x, y, 0.0)));
for i in 0..4 {
    let kind = CurveKind::Line { start: corners[i], end: corners[(i + 1) % 4] };
    drawing.curves.push(Curve { kind, construction: false, reference: false });
}
let inner = offset(&mut drawing, &[0, 1, 2, 3], Vec3::new(20.0, 10.0, 0.0), 5.0).unwrap();
assert_eq!(inner, [4, 5, 6, 7]);
let sizes: Vec<f64> = areas(&drawing).unwrap().iter().map(|area| area.size).collect();
assert_eq!(sizes, [600.0, 600.0]); // the hole of 30 x 20 and the frame around it
```

`cargo run --example constraints` draws a triangle and a circle badly and lets constraints put them right: [constraints.rs](../echoes_kernel/examples/constraints.rs).

## Method

`areas` hands the curves to `area2d::enclosed`; construction curves enclose nothing. Curves beside the plane of the sketch enclose areas in the plane in which they lie themselves, level or not; `Area::place` is that plane. `offset` and its sisters look for the border of what the old curves sweep over: all curves on which that border can lie, beside the old ones, in their corners and at open ends, are cut where they meet, and each area between them is asked whether it was swept. So sides that vanish or meet, and outlines that fall apart, need no rule of their own. Beside an ellipse or a spline runs a spline of degree 5 within 0.0000001 mm of the true curve. `medial_axis` rolls the largest ball that fits along the whole border and notes where it goes from one side to another. Each line is found from both of its sides, and both have to agree. Beside lines, arcs and corners it is a conic, written exactly as a spline of degree 2. `roof` moves all sides inwards at once, from one event to the next, which gives the straight skeleton. Projecting asks `body::Look` where a curve falls, and then sorts: a spline that is a circle becomes one, and of curves that cover each other the longest stays whole and the others give only the rest. The outline of a solid is `body::shadow`; for surface bodies the curves enclose areas, and each is asked whether a face lies above a place inside of it. A cut is the crossing of every face with the plane, with the borders of the faces that lie in it. A fitted spline is the cubic curve through its points with the straight distances between them as steps. An open end without a direction of its own follows the four points next to it; a closed one is equally smooth everywhere. The solver and the letters have READMEs of their own that explain them.

`letters` does not read font files. It asks a font through the trait `letters::Font`, and `io::font::Face` is one.

## To a face

A sketch is flat, and the solver knows nothing of faces. `face_trace` puts into the sketch what a face leaves in its plane: a line for a plane, a circle, an ellipse or another curve for a round face, all of them fixed. `FaceTrace` then uses the rules that the solver has:

| Method | Holds |
| --- | --- |
| `point_on`, `line_on` | a point or a line in the face |
| `line_parallel`, `line_square`, `angle` | a line parallel to a flat face, square to a face, or at an angle to a flat one |
| `distance` | a point, or a line that is parallel, at its true distance from a flat face. In the sketch that is the distance divided by the sine of the angle between both planes |
| `beside` | a point or a line at a distance outside or inside of any plane, cylinder, cone, ball or ring |
| `measure` | nothing: it tells the true distance |

A face parallel to the sketch has no trace. There a rule holds always, and nothing is added, or it is refused with the distance. A line is square to a face only where the normals of the face lie in the sketch; otherwise the refusal names the angle. The trace does not follow the body: when the face moves, make it again on the sketch as it was before.

## Limits

- Nothing lies farther than 1000 km from the origin, and an ellipse is at most a million times as long as wide.
- `offset` gives an empty list when nothing is left; that is no error. A flat end of `outline_around` that cuts through a place in which a spline bends more sharply than the distance is missing.
- `medial_axis` and `roof` refuse areas whose borders touch each other or themselves. A roof over a side that is not straight is missing.
- Projected lines, circles, ellipses and splines are exact, and so are circles in light from a point, as splines of degree 2. The curves on which a spline face or a ring turns away, and cuts through them, are splines at most 0.000001 mm beside the true ones.
- One spline that covers a part of its own way twice comes once when it is a circle, or when it turns and runs back over itself: then as a new spline within 0.000001 mm. A closed free curve that goes around twice stays as it is.
- `Drawn::follow` knows edges and faces by their numbers. After the same steps with other sizes they are the same; when the body has other edges than before, a curve can jump to another one.
- `cut_body` refuses a plane that runs so close beside a round or free face that it cannot be settled whether they meet.
- `medial_axis` and `roof` refuse areas whose borders touch each other or themselves. A roof over a side that is not straight is missing. The middle line of an outline of about thirty spline pieces takes 4 to 9 seconds.
- `project` is not written yet and says so in an error.
- `edit::extend` lengthens a spline of one piece as what it is, and one of several pieces as a parabola with the direction and the curvature of its end. What other programs do there differs from one to the next.
- `edit::Linked` ties copies by rules of the solver, but not the shapes of ellipses, splines with given directions and exact curves: `follow` puts those in place.
- A trimmed or stretched fitted spline becomes an exact curve: its points no longer steer it. Uneven scaling turns circles into ellipses.
- `shapes::touch` takes lines, circles and ellipses as a whole, also where the touching place lies beyond the drawn piece; `Touch::on_piece` tells. `touch::centres` knows points, lines and circles only.
- Areas thinner than 1e-5 mm are none. They come in the order in which Fusion lists them, as far as its files show it: `areas` describes it, and `in_known_order` says of which areas it is known.
- `auto::propose` does not look for rows, rings and grids of equal things: it ties each by its own distances. A direction given at the end of a fitted spline has no size that holds it, and is `Missing` unless something touches there. At most six rules tie something to a spline or ellipse where no common point is. Among many splines that run across each other the rules together can have several solutions; then it answers with a `Limit` (none of 300 random heaps did), and may take more than ten seconds. A plate with 150 holes takes about one.
- `area_of_face` takes flat faces only.
- The solver finds a place near the drawn one. When a constraint can hold in several places it does not list them.
