# Solver

Moves the points and sizes of a sketch, as little as possible, until its constraints and dimensions hold, and says what is still free, said twice or contradictory.

## For a drawing

```rust
use sketch::solver::{Constraint, Entity, Links, solve};

let links = Links {
    fixed: vec![Entity::Point(0)],                          // the origin, and what the user has fixed
    constraints: vec![Constraint::Horizontal(0)],           // by the numbers of the curves and points in the drawing
    dimensions: vec![],
};
let state = solve(&mut drawing, &links)?;                   // num::Error; the drawing is then as it was
```

- Curves that are a `reference`, exact curves and points off the plane never move. An exact line, circle, arc or ellipse in the plane can be constrained to; another exact curve, or anything that has a point off the plane, cannot.
- The fault of an error is `Refused` for a contradiction and for what does not go together, `Missing` for what the solver cannot do yet, `Broken` for a number that nothing has.
- `Sketch::of(&drawing, &links)` gives the solver's own form, for `state`, `measure`, `angle_at`, and to look at a `Trouble` instead of its text.

## Without a drawing

```rust
use sketch::solver::{Along, Constraint, Size, Sketch, Trouble};

let mut s = Sketch::default();
let origin = s.fixed_point(0.0, 0.0);                       // never moves
let (a, b) = (s.point(1.0, 2.0), s.point(31.0, 2.5));
let line = s.line(a, b);
s.constrain(Constraint::Horizontal(line));                  // gives its number, as in Link::Constraint(0)
let width = s.dimension(Size::Distance { from: a, to: b, along: Along::Aligned }, 40.0);
let state = s.solve()?;                                     // state.free: directions left; is_fully_defined()
s.dimensions[width].value = 50.0;                           // change a value, then solve again
```

- **Units**: millimetres and radians.
- **An error leaves the sketch as it was.** `Trouble::Contradiction` names the constraints and dimensions involved and how much is missing at the best compromise.
- **Said twice**: a sketch that repeats itself without a contradiction is solved, and `state.repeated` names what is superfluous. A program that wants to refuse such a constraint takes it out again.
- **Vanished**: a sketch is also solved when a circle shrinks or a line shortens to nothing on the way. `state.vanished` names these curves, so that a program can refuse it or say it.
- **Nearest** means: the sum of the squares of all ways of points, and of all changes of radii, is as small as possible near the start. What holds already stays to the last bit. Same input, same bits.
- **Sides stay**: a distance keeps the side on which its point is drawn, a tangent circle stays outside or inside. To change sides, move the points first.
- **Driven dimensions** hold nothing. `measure` gives their value.

## Names, formulas and what is still free

```rust
use sketch::solver::formula::{Formulas, text};

let mut formulas = Formulas::default();
formulas.set("height", "30 mm")?;
formulas.set("width", "2 * height + 1/4 in")?;              // `formula/mod.rs` lists units and functions
let names = vec![("width".to_string(), width)];             // names of dimensions, by their numbers
let (state, values) = s.solve_by(&names, &formulas)?;       // the values of all formulas and named dimensions
let label = text("{width:.1} mm wide", &values)?;           // as ParametricText in Fusion
s.movements()?;                                             // Anywhere(point), Along(point, angle), Size(curve)
s.report(&state);                                           // the same in words, and what says nothing new
```

- A formula may read a driven dimension, also one that depends on the formula. The solver then looks for the size at which both agree to 1e-9 mm, and refuses it when there is none.
- `solver::solve_by` does the same with a drawing and its `Links`.
- `Sketch::explain` gives a `Trouble` in words: `dimension 2 (the distance from point 0 to point 2)`.

## Kinds, and their names in Autodesk Fusion

| Fusion | Here |
|---|---|
| Coincident, Horizontal, Vertical, HorizontalPoints, VerticalPoints, Parallel, Perpendicular, Collinear, Concentric, MidPoint, Equal, Tangent, Smooth, Polygon, Offset | the same name |
| Symmetry | `Symmetric` |
| CircularPattern, RectangularPattern | `Turned`, `Shifted`, with numbers for angle and distance |
| isFixed | `fixed` of a point or a curve |
| Linear | `Size::Distance` aligned, horizontal or vertical |
| Offset | `Size::Offset`, from a line to a point or to the middle of a parallel line |
| Angular | `Size::Angle`; `angle_at` picks the sector in which the text stands |
| Radial, Diameter, EllipseMajorRadius, EllipseMinorRadius | `Radius`, `Diameter`, `FirstRadius`, `SecondRadius` |
| ConcentricCircle, TangentDistance, LinearDiameter, OffsetCurves | `Gap`, `Reach`, `AcrossAxis`, `OffsetOf` |

Fusion has no name for these: `SameLength` (curves of any two kinds), `Row` and `Ring` (copies whose step is free or a dimension), `Aside` (points at one distance from any curve), `Along::Direction` and `Along::Line`, `Slope`, `AngleAt`, `Sweep`, `Length`, `StepOf`, `SpanOf`.

All rules hold on lines, circles, arcs, ellipses, pieces of ellipses and splines of both kinds wherever they have a meaning. Where they have none, or it is not written, `Trouble::Unsuitable` says so. Ends: lines, arcs and pieces of ellipses go on beyond their ends, splines do not.

**Not there**: the offset of an ellipse or a spline as a curve (it is neither; `Aside` holds points at a distance), the distance from the near side of one ellipse or spline to the far side of another, closed fitted splines mirrored onto each other that begin at different points, and the kinds that refer to a surface (CoincidentToSurface, LineOnPlanarSurface, LineParallelToPlanarSurface, PerpendicularToSurface and the two distances to a surface). They give `Trouble::Unsuitable`, or have no name here.

## Method

1. The sketch falls into parts that share no point that can move. Each is solved alone (`mod.rs`).
2. Every constraint and dimension becomes one or more equations whose value is a length in millimetres, so one limit fits all: 1e-9 mm (`equations.rs`). Their derivatives are exact, carried forward with each number (`number.rs`).
3. Gauss-Newton steps, each the shortest that closes the gaps as far as the straight picture reaches, with a leash around the start when a step makes things worse; then the way back to the nearest solution (`part.rs`).
4. Where a rule touches an ellipse or a spline, the place on it is an unknown of its own that follows the points (`contact.rs`, `track.rs`). A shortest or longest distance is checked along the whole curve afterwards, and the solver begins again when it has found another place.
5. Which equations say something new, and how many directions stay free, comes from an orthogonal basis of their gradients at the solution (`rows.rs`).

## Checks

- `solver_drawing.rs`: a drawing is solved, what must not move stays, errors have the right fault.
- `solver_kinds.rs`: each kind with a result by hand, from nearly right, from far off, and against a contradiction that has to be named.
- `solver_known.rs`: cases of an earlier solver with another method, with its results.
- `solver_parts.rs`: sketches as programs draw them for parts, then with another size.
- `solver_curves.rs`, `solver_rules.rs`: every pair of kinds of curves, lengths, copies and sizes, measured by sampling the curves.
- `judged_sketch_solver.rs`: against OpenCascade, the cases of `cases/judged/sketch-solver*.txt`.
- `solver_formulas.rs`, `solver_named.rs`: formulas by hand, dimensions that they drive, what can still move, messages.
- `solver_random.rs`: random sketches find back, a new value moves as little as possible, same bits, time for a large sketch.

`solver_check` measures every result with formulas of its own.

## Not known yet

Other programs may decide these in another way. They have to be measured there before a design that relies on them can be taken over:

- which way a sketch goes when a constraint can hold in several places; here it is the shortest;
- which end moves when both are free; here both, by half;
- what happens when a new value would turn a small line around or let a circle vanish; here it is a contradiction, a jump to the next solution, or a curve without a size, which `state.vanished` names.
