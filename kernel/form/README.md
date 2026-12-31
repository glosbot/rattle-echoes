# form: sculpted bodies

A *cage* is a net of points and faces with any number of corners. This crate makes cages, changes them, and turns their smooth surface into an exact body of spline faces.

Lengths in millimetres, angles in radians.

```rust
use body::Shapes;
use form::{Faces, Limits, Meets, quad_ball, smooth_body};
use num::Vec3;

let ball = quad_ball(Vec3::ZERO, 20.0, 2, Meets::Surface)?;
let mut shapes = Shapes::default();
let (body, smooth) = smooth_body(&mut shapes, &ball, Faces::Large, &Limits::default())?;
assert!(body.solid && smooth.gap <= 0.0005);
# Ok::<(), num::Error>(())
```

## The smooth surface

`smooth_body` gives the surface to which the refinement of Catmull and Clark (1978) runs. Edges and points can be sharp, for ever or for some steps (DeRose, Kass and Truong, 1998). Where four faces meet in a point, or two beside a sharp edge or a rim, the surface is a cubic spline, and the body has exactly that spline. Around the other, special points each face ends in a small piece; its distance from the true surface and the angle at its edges are measured, and the pieces get smaller until both keep the `Limits`: 0.0005 mm and 0.3 degrees when nothing else is said. `Smooth` says what was reached.

In a few points the surface has no tangent plane, however fine the pieces are: at a sharp point between smooth edges, at a point with only two edges, and on a sharp line with four or more faces on one side. The kink there is not looked at; the pieces are divided until they are shorter than ten times the largest distance.

A closed cage gives a solid, an open one a surface body. `Faces::Large` puts faces together where that is possible, `Faces::Each` gives one face for each face of the cage.

## What it can do

| To | Use |
| --- | --- |
| begin | `cuboid`, `sheet`, `cylinder`, `ball`, `quad_ball`, `ring`; from outlines `extruded`, `turned`, `lofted`, `swept`; around a network of links `pipe` |
| choose | `edge_loop`, `edge_ring`, `face_strip`, `shortest_way`, `edges_between`, `faces_with`, `points_of` |
| move | `move_points`, `move_faces`, `move_edges`, `pull_soft`, `along_normals`, `pull_surface` |
| divide | `insert_point`, `insert_loop`, `cut_face`, `cut_faces`, `divide_faces`, `divide_all_flat`, `inset`, `bevel_edges`, `slide_edges`, `Cage::refined` |
| add | `extrude_faces`, `extrude_each`, `extrude_edges`, `fill_hole`, `bridge`, `thicken`, `surface_offset` |
| join and take away | `weld_points`, `weld_near`, `merge_edges`, `merge_rims`, `unweld_edges`, `erase_edges`, `erase_points`, `delete_faces` |
| make sharp | `crease`, `uncrease`, `crease_angle`, `crease_border`, `sharp_points`, `unsharp_points` |
| keep both sides alike | `mirrored_half`, `turned_copies`, `Symmetry`, `symmetric` |
| make even | `flatten`, `straighten`, `cylindrify`, `round_loop`, `smoothen`, `even_spacing`, `match_rim` |
| come from elsewhere | `cage_of` an exact body, `quads_of` a mesh, `fit`, `fit_points`, `pulled_onto`, `Cage::through` given places |
| have T-junctions | `TCage`: a grid of its own per face, points may end inside; `divided` adds points and leaves the surface as it is |
| check | `Cage::check`, `crossing` |

Every operation takes a cage and gives a new one; wrong input is refused with a word about the reason.

## What it cannot do

- `smooth_body` gives a `Limit` when so many faces meet in one point that the limits cannot be kept (20 are fine, 60 are not), and for more than 200000 faces.
- `cage_of` does not take faces with holes, closed faces without a border other than those of balls and rings, or round faces of more than half a turn.
- `insert_loop` refuses a strip that crosses itself, `inset` faces whose border touches itself.
- `swept` has no mitre at bends: it gets thinner there by the cosine of half the angle.
- T-junctions right beside a special point are refused, see `TCage`.
- Points farther than 1000 km from the origin are refused.
- `thicken`, `extrude_faces` and `extrude_each` look for a crossing of the new surface with `crossing` and refuse it. A point that is sharp for ever between smooth edges is a needle, whose second layer goes through the first at any thickness unless the cage is as even there as a cube: give it a few sharp steps instead.
- After all other operations, whether a surface crosses itself is looked at only when one asks for it with `crossing`.
- `fit` comes close slowly: a ring onto another ring needs some hundred rounds and not the usual 40. `Fitted::settled` says whether it came to rest.
- `Limits` far below the usual ones end in a `Limit` where rounding is larger than what is asked, as in a cage 100 m from the origin.
- `TCage::divided` ends in a `Limit` within two faces of a round corner of a rim: divide first, or keep that corner sharp.
- The surface itself takes tenths of a second. Bodies get triangles within 0.002 mm, and that takes longer: a million of them takes about 8 s, and `measure` 4 s more.

Proof: `tests/`, and the cases of OpenCascade and OpenSCAD in [`cases/judged`](../cases/judged), the files `forms_*`.
