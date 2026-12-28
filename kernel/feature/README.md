# feature: the steps that make bodies

Each step takes sketch areas or bodies and gives back a new body. It never looks at the other bodies of a design: joining and cutting with them is one more call, to `body`. Needs `num`, `geom`, `area2d`, `body` and `sketch`.

| Function | Does |
| --- | --- |
| `extrusion` | everything an extrusion can begin and end at: a distance, faces, a surface, the next body, through all; to one or both sides, along any direction, with a taper for all sides or for single ones, as walls along an outline, of several areas at once |
| `extrude`, `revolve` | push an area along its normal, straight or with a taper, or turn it around an axis in its plane |
| `revolve_to`, `revolve_thin`, `revolve_thin_to`, `revolve_face`, `revolve_aslant` | the same turn up to a face, plane, point or body, or from one limit to another; as a thin wall along the outline; of a flat face around one of its edges; and of an outline whose plane does not hold the axis |
| `loft`, `sweep` | a skin through several outlines, or one outline along a path |
| `loft_with`, `face_section` | a loft with conditions at its ends, straight sides or corners joined by hand (`LoftWays`); the face of a body as a section |
| `sweep_by` | the same with a say in the corners, a taper, a part of the path, and what the outline follows: an axis, the bend, one or two guides, a face |
| `sweep_solid` | the room that a solid passes through on a path |
| `pipe`, `evolved` | a round, square or triangular section along a path; one cross-section around a flat outline |
| `coil` with `wire` | an outline wound around an axis, on a cylinder or a cone, or as a flat spiral |
| `compression`, `tension` | springs of round wire: ends closed or open, ground or not; hooks and legs |
| `thread::cut`, `thread::rod`, `thread::shown` | a thread cut into a pin or a hole, a threaded rod, and what a drawing shows of a thread that is not modelled; `thread::find` looks sizes up in the tables |
| `cuboid`, `cone`, `sphere`, `torus`, `elliptical_cone` | simple solids; a cylinder is a cone with two equal radii |
| `sew` | a body from flat faces |
| `hole::hole` | straight, tapered and pointed holes with counterbores and countersinks; `hole::for_screw` and its neighbours take the sizes from tables. These follow published charts and were not checked against the standards themselves |
| `plastic::…` | parts of housings: `rib`, `round_rib` and their slots, `web`, `boss` and `screw_boss`, `snap_hook` with strain and forces, `snap_window`, `lip` and `groove`, `rest`, `grille` |
| `moved` with `turn`, `mirror`, `scale` | the same body elsewhere |
| `rows`, `grid`, `circle`, `circle_level`, `screw`, `along` | where the copies of a pattern go: rows, around an axis, turned or not, on a staircase, along a path |
| `square`, `hexagonal`, `random` with `onto_points`; `onto_frames` | copies on a grid or at random inside an outline, on given points, in given frames |
| `combined`, `without`, `varied` | a pattern of a pattern, copies left out, size or angle that change from copy to copy |
| `copies`, `joined`, `mirrored` | bodies at all places, one by one or as one body; a solid with its mirror image |
| `repeated`, `repeated_faces`, `feature_of` | steps done again elsewhere: with their tools, or known only by their faces |
| `surface::stitch`, `stitch_pieces` | sew surface bodies or single faces together, over gaps up to a stated size; a solid when it closes |
| `surface::unstitch`, `delete_faces`, `reverse` | take faces out as surface bodies, leave faces away without closing the body, turn the front around |
| `surface::divided`, `trim` | divide surface bodies by planes, bodies and sketches, and keep some of the pieces |
| `surface::untrim` | a face without its holes, or without all of its borders |
| `surface::ruled`, `ruled_between` | strips of straight lines from the edges of a face, or between two curves |
| `surface::patch`, `patch_border` | close a border: flat, over three or four sides, or going on from a surface body |
| `offset_face`, `round_face`, `move_face`, `replace_face`, `delete_face`, `open_face` | push, widen, move, replace or take away faces of a finished body; the neighbours follow and roundings beside them come back. [The cases](../cases/judges/ops/faces.py) |
| `split` | one body into several, by a plane, a solid or a surface body, which goes on in its own shape if asked |
| `spaces` | the closed rooms between planes, surface bodies and solids, each as a solid, or some of them as one |
| `split_face` | divides faces along curves on them, by a plane, a body, or a sketch that is thrown onto them |
| `letters_straight`, `letters_wrapped` | letters raised from faces or cut into them: pushed straight onto any faces, or bent around a cylinder or cone without stretching |
| `fillet`, `chamfer`, `shell`, `offset`, `thicken`, `extend` | change faces and edges; `tangent_chain` finds the edges that go on into each other, `tangent_run` puts them in order |
| `draft` | walls lean around a plane or an edge, on one side of a parting plane or on both |
| `project_on`, `wrap_on` | curves on a body: thrown along a direction or from a point, square to the faces, to the nearest place, or wrapped around a cylinder or a cone |
| `split_silhouette` | faces divided where they turn away from a direction |
| `slopes`, `undercuts` | how far each face leans, and what does not come out of a mould |
| `parting`, `parting_surface`, `split_mould` | where a mould is divided, and its two halves |
| `allow_shrinkage` | a part larger by what it shrinks, evenly or not |

## What every step keeps

- **Closed.** A solid has every edge twice, once in each direction, or the step returns an error.
- **Exact surfaces.** Each triangle has the number of its surface in `body::Shapes`. A step that is given lines and circles makes planes, cylinders, cones, spheres and tori, never splines instead. Ellipses and splines leave spline surfaces.
- **One grid.** The points on a round surface depend on the surface and its place in space, not on the step or the sketch. So a revolved pin, an extruded one and the hole for both have the same facets.
- **Smooth borders.** Where two surfaces touch without a corner, nobody can find the edge from the surfaces alone; the step stores it in `Shapes::borders`.
- **Nothing left out.** What is not written yet returns `Fault::Missing`. The comment of each function lists it.

## Method

An outline is divided into points once, and the ends and the sides use the same points, so the mesh is closed without sewing. Two extrusions beside a common curve get the same surface, and therefore no face between them when they are joined.

A loft runs through its sections as smooth curves would, with spline surfaces of degree 3 across them. The module `skin` lists the rules. A chamfer or a fillet makes closed tools along its edges and lets `body` cut them off or join them. Along ellipses and splines a ball is rolled step by step, and the faces it leaves are put in place of the old ones. Where a face beside a closed chain ends before the ball has passed, the ball goes on around its edge; that is chosen and not compared with Fusion. Edges that are smooth already are left out, unless there are no others; that is chosen, too. Where a face beside a closed chain bends more sharply than the ball, the ball touches both walls of the bend at once and the rounding gets a sharp crease there. Two creases on the same side need 0.75 radii of the ball's way between them, otherwise `fillet` refuses; that number is chosen, between what Fusion made and what it refused. Where edges branch and the roundings that meet at an edge leave nothing of it for its own, `fillet` refuses them; it is assumed that Fusion does so, too. An inner edge together with a sharp outer one beside it whose rounding takes away more than half of it is a `Limit`: nobody can tell whether Fusion refuses it. Where an inner edge meets an outer one at an angle, each rounding ends at the third face as if the other one were not there; what the inner one adds is joined first, then what the outer one takes away is cut. That is chosen. So is what a rounding does around a corner whose radius is smaller than its own: it follows the corner as far as its axis, and beyond that the roundings beside it meet in a mitre. In a corner of three roundings with one large radius and two smaller ones the large one is made first, and the others run around it along an arc, on which the radius grows evenly if they are different; that is chosen, too. Where a radius changes along its edges, the ball rests in the plane square to the edge at each length walked, and the rounding is the arc between the two places that it touches. How the radius goes between the given places, and that a ball that grows while it rolls would lie a little farther out, is said at `Radius::Along`; it is chosen, too. `chosen` lists which of these rules a rounding needs, and `fillet_and_rules` gives the body and that list together, with the ball rolled only once. Not written yet along ellipses and splines: a ball that runs into another part of the body; and a bend that is narrower than the ball on an open chain, at the end of a face, on both sides of one stretch, or together with a way around an edge.

In a pattern the original is always the first place and never moves. `repeated` copies every tool as it is, so a hole that ended in a face does not grow to one that is farther away, and it refuses copies that do nothing instead of leaving them out. `feature_of` closes chosen faces with pieces of the surfaces around them; the solid behind them was cut away where the body is empty there, and joined where it is full. Before such a tool is copied, its pieces on round surfaces move out by 0.006 mm: the facets of a copy and those of the body are not the same, and a film would stay between them. Along a path copies turn with a frame that never turns around the path itself, and in a corner they take the direction of the curve that begins there.
## What happens to leaning sides

Every side moves square to its curve. While the end is far, sides become shorter and vanish, an arc shrinks into its centre or grows until it meets itself, the bend of a curve folds, corners run into sides, and an outline falls into several. `extrude/walk.rs` goes from one such event to the next and leaves a face for each side and an edge for each corner. When nothing is left before the end, `extrude` refuses, and `extrusion` with `closes` ends there in a tip or an edge.

`shell` moves all faces of the solid at once: each skin has the faces of the solid, on the surfaces parallel to theirs, and its corners and edges are where these cross. The inner skin is then cut out of the outer one. An opening is a face that stays where it is while the walls beside it move, so the cut ends in it. One that goes on into its walls without an edge has nothing that could cross; there a plug goes through the wall, square to it. At the end the distance between the skins is measured in the corners and in the middles of the edges and the triangles, and a wall that is thinner than asked is an error, never a body. A rounding that is not larger than the wall behind it vanishes: its neighbours go on until they cross, and the skin gets a sharp edge there. The cavity goes 0.01 mm out through an opening that is not flat, because the facets of two skins that end in one round face would not fit; where it would reach into a wall there, `shell` refuses.

`offset` and `thicken` move faces of a surface body in the same way. `extend` makes the faces at a free edge larger on their own surfaces, or adds new ones that touch them and go straight on. [`tests/judged_shell.rs`](tests/judged_shell.rs) compares 45 bodies made by these four with two other programs.

## What is measured, and what is assumed

A symmetric row or circle with an even number of copies has one more on the side to which its direction leads. That is chosen and not compared with Fusion.

`loft` through sections follows rules that were measured on faces which Fusion 360 wrote into STEP files, for smooth closed outlines with the same number of curves; there it stays within 0.0014 mm of them. Between two outlines of straight lines with the same number of corners it is the straight surface from corner to corner; a mesh that Fusion 360 wrote of five such lofts lies within 0.00001 mm of it.

A taper moves every side of the outline and lets it go on until it crosses its neighbours, so corners stay sharp. Four sizes that Fusion 360 measured agree with that to the last digit that was written down, two of them around corners that an arc makes; one, where the outline grows, would be a tenth smaller with round corners. The sharpest corner among them has 49 degrees. That sharper ones are not cut off either is an assumption. In one of the four a straight side vanishes on the way, and its neighbours go on until they cross. Fusion has also refused an outline with arcs in which two sides vanish; the reason is not known, and `extrude` does not copy that.

Not compared with any file: two outlines of bent curves, outlines with different numbers of corners, a point at an end, closed lofts, centre lines, the direction in which `sweep` twists, and **rails**. Of rails one pair of bodies is known, with and without them. In Fusion 360 the middle of a wide side then lay 1.7 times as far beside its true shape, and the body was up to 0.26 % larger; here two rails change it by 0.005 %. So that rule is not Fusion's. A program that uses rails should say so to the person who relies on the shape.

Of `shell` nothing was compared with Fusion 360. Assumed are: the skins go on until they cross, so edges stay sharp outside, too, and are not rounded with the thickness of the wall; openings lie where the faces of the solid were, also when the walls reach outwards; and the rim of an opening that goes on smoothly into its walls stands square to them.

The same holds for `offset`, `thicken` and `extend`. Assumed are: neighbours go on until they cross, and a free border goes along the normals of its face, so the rims of a thickened sheet stand square to it; `symmetric` gives the whole thickness to each side, not half of it; `extend` measures its distance on the new part and square to the edge, lets the edges beside go on in their own shape, and fills the corner between two chosen edges; a spline goes on with the slope and the curvature of its border.

## Limits

- Copies of faces are missing where the faces around them are round and do not meet along an edge that is there, where they are splines, meet at a very flat angle or are rounded at the rim, where more than two borders run around one round face, and for a boss whose hole goes on into something round. Of a pocket the floor may be left out, but not the walls, and not an island in it.
- Not written yet: lofts that end with the curvature of a face beside them and also have rails or a centre line, or that come back turned and have rails; a surface body swept with an outline that turns or grows around a corner; a rounded corner of a sweep with a slanted or stretched outline; `sweep_solid` for a turn in a corner of the path and for the other cases that its comment names; a rounding whose radius changes and that meets another one, runs around a corner with less room than its ball, or along edges that meet at an angle; an inner and an outer edge that go on into each other where the face between them only touches the raised part, or where the edge itself loses its angle; an inner edge that is rounded together with a sharp outer edge whose rounding takes away most of it, as at a wedge of 5 degrees over a pocket (where the rounding is wider than the whole face between them, it is refused); one that ends alone in a corner of more than three faces; and a corner of three roundings beside a round face, or with two equal radii and a smaller one.
- One rounding did not come to an end: two bends of the walls 0.3 mm apart, under a ball of 0.9 mm. It was stopped after two minutes. `a_tip_with_two_joints_close_together` in [`tests/edges/bends.rs`](tests/edges/bends.rs) is left out until somebody has found the reason.
- A single face at its end goes on on its own surface, but not a spline surface. Where it would get around a body with a spline or a torus face, it is missing. Neighbours that pass smoothly into each other need the same taper.
- With a taper the sides of ellipses and splines are fitted, to about 0.0000001 mm. Lines and arcs give planes and cones.
- `revolve` takes outlines of all curves. Edges to be bevelled are lines and circles beside faces that are straight across them. Edges to be rounded may also be ellipses and splines; where such a chain has two ends, faces have to stand across them.
- `revolve_to` ends up to 0.001 radians before a full turn, and a spline surface that is its limit has to be wide enough. `revolve_thin` has no walls along ellipses and splines.
- Letters cannot be wrapped around a sphere or torus without stretching, and are refused there. Not written yet: letters wrapped around spline surfaces, and a letter pushed straight that reaches under another part of the body.
- `shell`, `offset` and `thicken` name the face and refuse where a face would vanish that is no rounding; where walls run into each other; where four or more faces no longer meet in one place, within 1e-7 mm; and where faces that go on into each other get different distances. `shell` also refuses an opening that is not flat and ends at an inward edge, or lies nearer than 0.014 mm to another part of the body. A free border that comes to a sharp edge at a slant cannot be moved yet.
- `extend` refuses a border that runs into itself, as beyond the centre of a bend, or all the way round, and one that goes on until it runs into another face.
- A coil or a thread that touches itself or its neighbour is refused: a solid cannot do so. Closed ends of springs therefore keep a small gap. Threads: the sizes of the round glass thread for bottles are not in the tables, because no source confirmed them, nor are UN and UNS threads with constant pitch. Limits exist for ISO metric, UN, ACME and G threads, and for trapezoidal ones up to 90 mm with one start. **The numbers of threads come from formulas, published charts and in part from memory, and were not checked against the standards themselves**; [`thread/mod.rs`](src/thread/mod.rs) says which are least certain. A tapered thread is cut only into a pin or a hole whose wall is that cone.
- **OpenCascade measures the volume of a long thread with a flat crest or ground wrongly**, from our STEP file, too. The strips there are cylinder faces that wind around the axis once for each turn, and its integral over them does not settle. A rod of 1/2-13 UNC with a gap of 0.1 mm, 20 mm long, crest and ground flat, both ends cut 1.5 mm at 45 degrees, has 1894.1288 mm³ when its outline, cut by the two cones, is integrated over angle and height; `measure` says the same to 0.00001 mm³. OpenCascade 7.8.1 says 1893.29 by its plain integral and 1919.10, 1884.32 or 1890.86 when it is asked for an error of 1e-3, 1e-6 or 1e-9, each time with a claimed error that is far smaller. Its own mesh of the same file goes towards our number as it gets finer: 1893.68, 1893.81, 1893.83. So the body and the file are right. Compare such a rod by its mesh or by a formula, not by that integral.
- Uneven scaling is refused, because a cylinder has no exact surface after it.
- `wrap_on` bends a plane only around cylinders and cones, the surfaces on which nothing has to be stretched. A flat curve that passes a point in its own plane at less than a few thousandths of its length cannot be thrown from there; `project_on` says so.
- A loft that crosses itself is refused with the place, but walls that lie exactly in one another, or cross by less than 0.004 mm at less than 5 degrees, are not noticed. [`tests/judged_loft.rs`](tests/judged_loft.rs) compares lofts with two other programs.
- In a corner of its path an outline that turns is cut half way between the two directions, so a step stays there. `sweep` with its variants, `pipe` and `evolved` refuse a body that would cross or touch itself; a curved rim that only touches a flat wall within 0.002 mm between two points of the mesh can be missed.

## Examples

[`holes`, `cup`, `rail`, `edges`, `flange`, `letters` and `sections`](../echoes_kernel/README.md#examples) each build a body with this crate and print its volume.
