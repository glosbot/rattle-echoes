# geom

Exact curves and surfaces: points, derivatives, nearest points, boxes, crossings and facets. Needs `num`.

## What it holds

| | |
| --- | --- |
| `Frame` | a place with three unit axes at right angles, right-handed |
| `Curve` | line, circle, ellipse, spline. `Segment` is the piece between two parameters, walked from `start` to `end` |
| `Surface` | plane, cylinder, cone, sphere, torus, spline |
| `Spline`, `SplineSurface` | NURBS of degree 1 to 25: through points, fitted as in a sketch, extruded, revolved, cut, raised, reversed |
| `Spline::follows`, `Spline::shares` | how a fitted curve, or one of control points, moves when its points move: what a solver of sketches needs |
| `SplineSurface::through_grid`, `near_function` | a surface of degree 3 through all points of a grid (`Way` says how each direction begins and ends), or near the places that a function gives, without leaving their range |
| `Spline::fitted_with`, `CurveEnd` | the fitted curve with a given direction and a given bend at its ends; `Segment::beyond` says what both are at the end of any curve |
| `blend` | the curve that joins the ends of two others with the same direction (G1) or the same bend too (G2) at each end |
| `fairest` | the curve between two ends in a plane that bends least, as a thin batten does, or whose bend changes least; its length may be given |
| `Periodic`, `PeriodicSurface` | closed splines without a seam: a point can be moved and nothing breaks. `closing` finds them in a `Spline`, `opened` is the way back |
| `Spline::along` | a spline that follows a function of its parameter within a limit |
| `Surface::parallel` | the surface at the same distance everywhere beside another one, and how far it was measured from the true one |
| `SplineSurface::longer` | a spline surface that goes on beyond its borders |
| `Surface::drawn` | the curve in space of a curve that is drawn in the parameters of a surface |
| `patches` | surfaces in a border of curves, through nets and near points; ruled, longer and offset ones; the curvature at a point |
| `Finder` | many nearest points on one spline surface, faster than one by one |
| `Walker` | the derivatives of one spline surface at many places side by side, faster than one by one |
| `crossing` | where two surfaces, a curve and a surface, or two curves meet |
| `Surface::same` | whether two descriptions mean the same surface, within 1e-6 mm |
| `recognise` | a spline that is a line, a circle or an ellipse, and a spline surface that is a plane, a cylinder, a cone, a ball or a ring, each with a proven bound for the distance between the two; `closest` tells what a surface nearly is |
| `Segment::facets`, `Surface::facets`, `Patch` | points and triangles that stand for the exact shape |
| `Parabola`, `Hyperbola`, `Conic` | curves of their own with foci, directrix, asymptotes, length and nearest point; `Conic` is an arc between two tangents by its fullness rho. `piece` and `segment` give them exactly as splines |
| `Helix` | on a cylinder, on a cone or flat, right- or left-handed, with an even or a changing pitch; `segment` is a spline within a given limit |
| `curve_tools` | for every curve: cut, split, begin elsewhere, extend, offset, join, places at a length, curvature, special places; knots, degree and points taken out within a tolerance; through and near points; Bezier pieces. `curve_tools::near` finds all places where two shapes are nearest |

The parameter of a line is the length, that of a circle the angle. For surfaces a table at `Surface` says what u and v are. Normals of closed surfaces point outwards.

## Example

```rust
use geom::{DISTANCE, Frame, Surface};
use num::Vec3;
use std::f64::consts::PI;

let pin = Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 };
let foot = pin.nearest(Vec3::new(8.0, 0.0, 2.0));
assert_eq!((foot.u, foot.v, foot.distance), (0.0, 2.0, 3.0));

let half = pin.facets((0.0, PI), (0.0, 10.0), DISTANCE, (&[], &[])).unwrap();
assert!(half.triangles.len() > 24);
```

## Method

- **Nearest points** on round shapes come from formulas; for an ellipse the root of a falling function is found. On splines the search cuts the shape into pieces and follows the pieces whose hull of control points is nearest. It drops a piece only when its hull is farther than a point that was found already, so the answer is the nearest point of all and not of the neighbourhood where a search began.
- **Crossings** work the same way: both sides are cut into cells inside the hulls of a few points, pairs of cells that are apart are dropped, the others are cut on. Then the lines are traced. Two planes, a plane and a cylinder and other simple pairs give exact lines and circles.
- **Touching** is not crossing. Where two surfaces come within `crossing::TOUCH` (1e-6 mm) and have the same tangent plane, as beside a fillet, the answer is a `Touch`. What could not be settled is listed in `Crossing::unclear`, never guessed.
- **Through a grid**: knots at the parameters of the points, one row after the other, then across. An open row leaves its end with the slope of one polynomial through the eight points next to it and the far one. This is the rule of OpenCascade's `GeomAPI_PointsToBSplineSurface::Interpolate`; `tests/grid.py` made the table that the test compares with. OpenCascade itself computes these slopes with few digits: in a row of 12 points 22 mm long its surface lies 0.0007 mm beside its own rule, and in rows of 100 to 1400 points it was up to 0.07 mm.
- **Patches**: `coons` blends the points and weights of the borders after S. A. Coons (1967), `through_net` adds and subtracts the surfaces through both rows of curves after W. J. Gordon (1969). `filled` and `near_points` are thin plates (J. Duchon, 1977): splines of degree 5 over up to 64 cells, which keep their conditions by the method of multipliers. A border that is met only nearly is met within `Limits`, and the reached distance, angle and curvature are given back. `offset` is exact for round surfaces; the others are fitted within a distance that is given back.
- **A given bend** at the end of a fitted curve: what is added to the curve without it bends least itself, so it is a sum of four curves that are 0 in all points; how much the curve speeds up along its direction follows from the least integral. With the bend that the curve has anyway nothing is added.
- **The fairest curve** is searched as the angle of its direction, a sum of up to 120 Legendre polynomials of the length. So the integral is a sum of squares and only the arrival is not linear. Newton's method with these conditions finds where the integral is level; a last check of its second derivatives shows that it is lowest there, and where it is not, the search goes on beside it. The least bend is Euler's elastica (1744), the least change the minimum variation curve of H. P. Moreton and C. H. Séquin (1992). Ends for which the integral falls with the length without an end are refused.
- **Splines without a seam**: each point of a round is the polynomial of one step with its own knots as arguments (L. Ramshaw's blossoms, 1987). `closing` lets the knot at the seam count as few times as the limit allows, and compares the hull of the difference.
- **Drawn curves** are cubics between places of the drawn curve, with its true points and directions there. The steps are halved until seven places in each lie within the limit.
- **Parallel surfaces** of planes, cylinders, cones, spheres and tori are exact and of the same kind. Beside a spline surface lies no spline: the new surface has the degree 5, goes through true places, and its pieces are halved until its distance from the true one, measured at 25 other places of each piece, is within the limit of the caller. `Parallel::gap` is the largest distance that was found. Before that the curvature is looked at in the whole range: where the surface bends with a radius that the distance reaches, the parallel one would fold over itself, and that is refused.
- **Along a function** a spline of degree 5 goes through true places, and pieces that are too far away at one of five others are halved. Where the speed or the curvature jumps, the caller names the parameter, and the spline gets a knot there that lets them jump.
- **Beyond a border** a spline surface goes on with its point, slope and curvature there. An arc of degree 2 stays an arc; from the degree 3 on it is a parabola, which leaves a circle of the radius r by x⁴ / (8 r³) after the way x.
- **Facets** depend on the curve or the surface alone and not on the piece or the direction. So two faces get the same points on their common edge, and a pin and a hole of the same radius fit. `DISTANCE` (0.002 mm) is how far they may lie from the true shape when nothing nearby is thin.

## Limits

- Functions that give a plain value (`point`, `nearest`, `bounds`, `length`) expect curves and surfaces that pass `check`.
- Not here: surfaces of revolution other than the round ones (as splines they are exact). `Curve` has no kinds for parabola, hyperbola and helix: these are types of their own that turn into splines, the first two exactly. A curve in the parameters of a surface is not kept as such: `drawn` turns it into one in space.
- `through_grid` has no tolerance: noise in the points becomes waves. `near_function` smooths: a wave with ten parts to its length loses 6 % of its height, one with six parts 17 %.
- `patches::filled` with free sides that meet in a wide corner bends sharply there, and may not come nearer than about 0.00001 mm. `patches::near_points` wants one height for each place of its base.
- A `Spline` does not know that it is closed: `period` is `None`, and `is_closed` compares the ends. `Periodic` knows it, but `Curve` and `Surface` have no kinds for it: hand on `opened`.
- `fairest` finds the curve nearest to a calm guess, not the best of all with more turns. It has no battens whose height changes along them, and no gravity. Ends that lie in one place are refused. Where a direction turns far back and the given length is hardly more than the straight way, the bends are too sharp for it, and it says so.
- `blend` does not look whether the curve crosses itself, which a pull far above 1 can cause.
- `recognise` finds no parabola, no hyperbola and no surface of revolution other than the round ones. A shape above 1e8 mm counts as flat or straight.
- A cone goes on behind its tip and a torus may cross itself. Both parts count as the surface.
- `Surface::parallel` does not cover spline surfaces with a crease. `SplineSurface::longer` does not go on beyond a border that is one point.
- `facets` refuses a distance below 1e-6 mm and a radius of 1e9 mm or more.
- Where a spline surface turns by more than a right angle between two neighbouring points of a side, the triangle beside that side stands at about half of that turn to both ends. Closer to the surface it would need more points on the side, and the face next door would have to get the same ones.
- `Segment::offset` refuses a curve that bends more tightly than the distance, and does not notice when two far parts of the new curve cross.
- `Helix::segment`, `offset`, `without_weights` and `near_points` keep their limit at many places between two knots. `without_knots`, `lowered` and `simpler` keep it everywhere: the hull of the difference proves it.
