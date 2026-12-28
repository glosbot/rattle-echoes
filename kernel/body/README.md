# body

Solids and surface bodies as triangles that know their exact surface. Uses `num`, `geom` and `area2d`.

- **A body** (`Body`, `Mesh`): triangles within 0.002 mm of the true surface, each with the number of its surface. The surfaces stand in one table (`Shapes`) that all bodies of a design share.
- **A body from exact faces** (`faces::body`): makes the triangles for the faces and edges that a file holds (`exact::Body`).
- **A solid from single faces** (`faces::sew`): `Piece`s are surfaces with an outline and holes on them, or whole spline surfaces. Borders that run beside each other become one edge; the largest gap is measured, and one above the limit is refused. It finds out by itself which side is the outside, and gives the exact faces for a file as well as the triangles. For flat polygons alone `feature::sew` is shorter.
- **Cut, join, intersect, split** (`cut`, `join`, `intersect`, `pieces`): on the triangles, with every decision about a side computed without rounding. `common` takes many bodies, `cut_each` cuts several at once, `join_near`, `cut_near` and `common_near` take a nearness from 0.000001 to 0.005 mm, and `origins` says which face came from which. `contact` gives the faces at which two solids touch. `rough` tells after a join, a cut or an intersection whether a border had to stay as the facets give it.
- **Any number of bodies divided by each other** (`partition`): solids and surface bodies cut into all of their pieces, each with the bodies that it comes from. From these pieces are made: a choice of parts as one body or as several materials (`select`), surface bodies cut by or joined with others (`cut_sheet`, `common_sheet`, `join_sheets`), solids parted by surfaces that end inside (`split_solid`, `split_extended`), divided faces (`split_faces`), neighbours with one common face (`with_common_faces`), solids from a heap of faces (`from_heap`) and divided curves (`divide_curves`).
- **Faces and edges** (`topology`): a face is the triangles of one surface that hang together. Edges come back as exact lines, circles and ellipses, or as splines through places on both surfaces; lengths and areas are those of the exact shape.
- **A mesh for the eye** (`light`): fewer triangles for a picture, within a distance and angles that the caller names. No point is moved, the normals are exact, and faces share the points along their edges.
- **A flat section** (`section`, and `Sections` for many heights of one body): the areas that a plane cuts out of a solid, with holes, each piece of a border with the number of its surface. Lines, circles, ellipses, parabolas and hyperbolas are exact; any other curve is a spline at most 1e-6 mm beside the true one. `section_of_bodies` cuts several bodies at once.
- **Curves where bodies cross** (`crossings`, `crossings_with`): the curves that two bodies, or a body and a surface, have in common, in chains, each piece with the numbers of its faces.
- **Silhouettes and shadows** (`silhouette`, `shadow`, `outline`): the curves on round and free faces that a look along a direction or from a point only touches, and the areas that a solid covers, with holes.
- **Volume, area, centre, box** (`measure`): of the exact shape, right to about a millionth part. Less where a surface bends with a radius of a few times the 0.002 mm of the triangles: on a bolt of 0.8 mm height whose rims have a radius of 0.014 mm, the volume is off by a part of 0.00001 and the area by 0.0006.
- **Questions about the triangles** (`measure::Tree`): the nearest point, inside or outside, the smallest distance between two bodies, what two solids share. Build the tree once and ask it often. `measure::inertia` and `measure::bounds` give moments of inertia and boxes along any axes.
- **What a person reads off** (`measure::values`, `measure::values_between`): radius, length, area and volume of one body, face or edge; distance, that of the centres and angle of two. `measure::apart` is the exact distance alone.
- **A point on a face** (`measure::point_on_face`): on the exact surface, in the middle unless a hole is there.
- **A face by the parameters of its surface** (`measure::Patch`): its range, the places that belong to it, the normal out of the body, and the exact box around it.

```rust
use body::measure::{Place, Tree};
use body::{Body, Mesh, Shapes, measure, topology};
use geom::{Frame, Surface};
use num::Vec3;

// A corner cut off a cube of 6 mm: three faces along the axes and a slanted one.
let corners = [Vec3::ZERO, Vec3::X * 6.0, Vec3::Y * 6.0, Vec3::Z * 6.0];
let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
let mesh = Mesh { points: corners.to_vec(), triangles, surfaces: vec![0, 1, 2, 3] };
let plane = |through, normal| Surface::Plane { frame: Frame::around(through, normal).unwrap() };
let slanted = plane(corners[1], Vec3::new(1.0, 1.0, 1.0));
let planes = vec![plane(Vec3::ZERO, -Vec3::Z), plane(Vec3::ZERO, -Vec3::Y), plane(Vec3::ZERO, -Vec3::X), slanted];
let (shapes, body) = (Shapes { surfaces: planes, borders: Vec::new() }, Body { mesh, solid: true });

let size = measure(&shapes, &body).unwrap();
assert!((size.volume - 36.0).abs() < 1e-9);
assert!((size.centre - Vec3::new(1.5, 1.5, 1.5)).length() < 1e-9);
let faces = topology(&shapes, &body).unwrap();
assert_eq!((faces.faces.len(), faces.edges.len(), faces.corners.len()), (4, 6, 4));
let tree = Tree::new(&body.mesh).unwrap();
assert_eq!(tree.place(Vec3::new(1.0, 1.0, 1.0), 1e-6), Some(Place::Inside));
assert!((tree.nearest(Vec3::new(6.0, 6.0, 6.0)).distance - 12.0 / 3f64.sqrt()).abs() < 1e-9);
```

## Method

- **Operations** find where triangles of two bodies cross. Every question about a side is decided with exact signs, and what lies in one plane or on one line is decided the same way each time, as if one body were moved by an endlessly small step. So faces that lie on each other leave no skin and no gap. The result is checked: it is closed, every edge has two triangles, the volume lies between two wide bounds (a join has at least that of the larger body and at most that of both), and one point of each body is on the right side. When the check fails there is an error that holds the two bodies. A closed result that crosses itself, or whose volume is wrong within the bounds, passes the check.
- **Faces that hardly cross**: the facets of two surfaces less than 0.004 mm apart (twice what a facet may be off) go through each other many times. Where two such faces look the same way, the exact surfaces decide. The border is the curve in which they cross, or along which they only touch, as a rod and the ball at its end do. A join keeps the outer skin; a cut and an intersection keep the inner one, which is **assumed**: it follows from the join, but was not compared with a file of Fusion. Two skins are one only where the exact surfaces are at most 2e-6 mm apart, and there an edge of one of the bodies is the border; the face stays that of the first body (**assumed**, too). A step of 0.001 mm stays a step, and faces that look against each other, as in a narrow gap or a thin wall, are left alone. With a nearness of the caller's own (`join_near` and its kin) and in `cut_each`, whose results have to fit each other, the facets decide as before.
- **Edges** come from the two surfaces beside them, or from `Shapes::borders` where the surfaces touch without crossing, as beside a fillet.
- **Sections** follow the triangles that the plane cuts: they say how a border runs and on which surface. Then each piece becomes the curve in which its surface meets the plane, and two pieces share one point: where their curves cross, or where the plane goes through the curve stored in `Shapes::borders`. If there is no such point, that is an error that names the place. A curve without a name is followed on its surface by Newton's method from place to place, and a spline is laid through these places until it lies within 1e-6 mm at more of them. Silhouettes are found in the same way: the triangles say between which corners a face turns away from the viewer, the exact normals say where.
- **Curves where bodies cross** do not use the triangles but the surfaces with their exact borders (`geom::crossing`).
- **Measures** add to the volume of the mesh what lies between the facets and the exact surfaces. The volume of a cylinder is that of the cylinder.

## Limits

- Faces up to 2e-6 mm apart (twice `solid::TOLERANCE`) count as touching: a join closes such a gap, `contact` sees it, and a wall that thin vanishes without an error. Where one face lies wholly inside the other, so that no borders are above each other, the join closes less along x (2.5e-7 mm) and y (1e-6 mm).
- A body belongs to the table (`Shapes`) with which it was made, and does not know which one that is. An operation gives an `Argument` where a surface is not there, or where the body lies on none of the surfaces that it names within 0.1 mm, or on fewer than one in ten. A table of another design in which a few of them happen to fit is not noticed. Spline surfaces and the plane of `Frame::WORLD` do not count; tools have that plane for sides that are no surface of the design.
- Where the exact border of faces that hardly cross cannot be found, the body is closed but keeps the border of its facets, up to 0.002 mm beside both surfaces and with more pieces than needed. `rough` gives a place on it. Two known cases: rods of one size through each other, whose borders cross in a point at which both sides touch: joined they are exact, but at some angles neither what they have in common is, nor what one leaves of the other; and faces that hardly cross within one of the bodies.
- An edge that begins where its two surfaces touch, as at both ends of the inner edge of a ball's way around a corner, is followed from the nearest place at which they cross at more than 0.01. Where the mesh has many points before that place, it is not followed: the edge comes in up to ten pieces through the points of the mesh. Seen for a ball of radius 2 around corners of 20 and 21 degrees; at 26 other angles from 2 to 120 it did not happen. The volume is then 3e-7 mm³ beside the formula instead of 3e-9. At 3 degrees the same body has six crumbs of faces, for a reason that is not known yet.
- `faces::body` cuts a surface that is closed on all sides open along one straight line in each direction. When its holes leave no room for such a line, the face is refused.
- Two round bars of the same radius that cross at a right angle touch in two points. When one of them is turned around its own axis, their facets do not meet there, and a small bridge of one more face joins the two sides. The volume is right.
- `faces::sew` makes one closed shell. It does not divide borders: a circle fits a circle and not two halves of one. It does not see pieces that cross each other away from their borders.
- A section follows the triangles: where a round face reaches less than 0.002 mm through the plane, it can be missing. A plane that only touches a round face gives no area.
- A plane that touches the inner side of a ring cuts it in a curve that crosses itself (a torus of 5 and 2 mm around z at x = 3: two ovals that meet in a point). `section` gives a `Limit` there; 0.001 mm beside that plane it works.
- A silhouette and a shadow follow the triangles, too: a bulge that turns away from the viewer by less than the facets show, about 0.002 mm, can be missing.
- Two faces that run beside each other about 1e-6 mm apart are refused by `crossings`, with the place.
- A surface body can be measured, moved and used by `feature`, but not joined or cut.
