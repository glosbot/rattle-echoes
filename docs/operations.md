# What a full geometry kernel can do, and what this one can

The list on the left is what kernels and design programs such as OpenCascade and Fusion 360 offer: 157 operations, in 674 variants. **How much of it is validated, and what is left: [the validation report](validation.md)**, which is written from this list. Whoever adds or validates a variant changes its line here ([how](../.agent/specs/04_validation_report.md)).

- **compared**: a test in this repository compares it with OpenCascade or OpenSCAD.
- **own test**: a test in this repository checks it without another program, as against numbers worked out by hand.
- **compared elsewhere**: its results were compared with those of Fusion 360, for parts that are not public. No test in this repository is noted for it.
- **missing**: nobody has written it.

[How a result is checked](checking.md) says what such a comparison is, and what it does not show. A number behind a program counts the cases that it judged.

## Sketch: curves

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Point | everyday modelling | in the plane | compared elsewhere |  |
| Line | everyday modelling | between two points | compared elsewhere |  |
|  |  | in space, off the plane | compared | [validate-rest-sketch](../kernel/cases/judged/validate-rest-sketch.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | by its middle and one end | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 9, OpenSCAD 8, a formula 10 |
| Rectangle | everyday modelling | by two corners | compared elsewhere |  |
|  |  | by three corners, turned | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | by its middle | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 5, OpenSCAD 4, a formula 5 |
| Regular polygon | often wanted | around or inside a circle, any number of sides | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 12, OpenSCAD 12, a formula 12 |
|  |  | by one side | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
| Slot | often wanted | straight: by the centres, by the middle, by the whole length | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 14, OpenSCAD 12, a formula 14 |
|  |  | bent along an arc: by three points, by the centre | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 14, OpenSCAD 12, a formula 14 |
| Circle | everyday modelling | by centre and radius | compared elsewhere |  |
|  |  | through two points, through three points | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 11, OpenSCAD 8, a formula 11 |
|  |  | touching two curves with a given radius | compared | [sketch-edit-touch](../kernel/cases/judged/sketch-edit-touch.txt): OpenCascade 12, a formula 12 |
|  |  | touching three curves (lines, circles, splines) | compared | [sketch-edit-touch](../kernel/cases/judged/sketch-edit-touch.txt): OpenCascade 12, a formula 8 |
|  |  | circle, arc and ellipse through points | compared | [curves](../kernel/cases/judged/curves.txt): OpenCascade 14, OpenSCAD 14, a formula 8 |
| Arc | everyday modelling | by centre, start and angle | compared elsewhere |  |
|  |  | through three points | compared elsewhere |  |
|  |  | off the plane of the sketch | compared | [validate-rest-sketch](../kernel/cases/judged/validate-rest-sketch.txt): OpenCascade 5, OpenSCAD 5, a formula 5 |
|  |  | by centre, start and end | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 6, OpenSCAD 5, a formula 6 |
|  |  | going on from a curve without a corner | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 6, OpenSCAD 5, a formula 6 |
| Ellipse | everyday modelling | whole | compared | [by hand](../kernel/sketch/tests/curves.rs), [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 2, OpenSCAD 1 |
|  |  | a piece by angles, a piece by its ends | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 18, OpenSCAD 13, a formula 18 |
| Conic arc (parabola, hyperbola, by rho) | special fields | by two ends, their tangents and a fullness (rho) | compared | [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 10, OpenSCAD 9, a formula 10 |
|  |  | parabola and hyperbola as curves of their own | compared | [curves_conic](../kernel/cases/judged/curves_conic.txt): OpenCascade 18, OpenSCAD 18, a formula 12 |
|  |  | by its fullness: ellipse, parabola, hyperbola | compared | [curves_conic](../kernel/cases/judged/curves_conic.txt): OpenCascade 7, OpenSCAD 7, a formula 1 |
| Spline through points | everyday modelling | open, ends free | compared elsewhere |  |
|  |  | closed | compared elsewhere |  |
|  |  | with a given direction at an end | compared | [by hand](../kernel/sketch/tests/solver_known.rs), [curves-2_ends](../kernel/cases/judged/curves-2_ends.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | closed with a given direction | compared | [curves_closed](../kernel/cases/judged/curves_closed.txt): OpenCascade 12, OpenSCAD 12, a formula 1 |
|  |  | with a given curvature at an end | compared | [curves-2_ends](../kernel/cases/judged/curves-2_ends.txt): OpenCascade 17, OpenSCAD 17, a formula 17 |
|  |  | open with directions at any point | compared | [curves_through](../kernel/cases/judged/curves_through.txt): OpenCascade 22, OpenSCAD 22, a formula 6 |
| Spline pulled by its points | often wanted | degree 3 and 5, open | compared | [validate-rest-sketch](../kernel/cases/judged/validate-rest-sketch.txt): OpenCascade 11, OpenSCAD 11 |
|  |  | an exact NURBS curve put into a sketch | compared | [validate-rest-sketch](../kernel/cases/judged/validate-rest-sketch.txt): OpenCascade 6, OpenSCAD 6, a formula 4 |
|  |  | as a sketch curve whose length and nearest point can be asked by a program | compared | [curves-2_ask](../kernel/cases/judged/curves-2_ask.txt): OpenCascade 16, OpenSCAD 12, a formula 15 |
| Curve that joins two curves smoothly | special fields | same direction at both ends (G1) | compared | [curves-2_blend](../kernel/cases/judged/curves-2_blend.txt): OpenCascade 6, OpenSCAD 4, a formula 4 |
|  |  | same bend at both ends (G2) | compared | [curves-2_blend](../kernel/cases/judged/curves-2_blend.txt): OpenCascade 16, OpenSCAD 14, a formula 14 |
| Helix and spiral | everyday modelling | helix on a cylinder: pitch and turns, left and right handed | compared | [curves_helix](../kernel/cases/judged/curves_helix.txt): OpenCascade 17, OpenSCAD 17, a formula 17 |
|  |  | helix on a cone, with a pitch that changes | compared | [curves_helix_cone](../kernel/cases/judged/curves_helix_cone.txt): OpenCascade 17, OpenSCAD 17, a formula 17 |
|  |  | flat spiral | compared | [curves_spiral](../kernel/cases/judged/curves_spiral.txt): OpenCascade 15, OpenSCAD 15, a formula 15 |
| Curves on a face | special fields | drawn in the parameters of the surface | own test | [by hand](../kernel/geom/tests/drawn.rs) |
|  |  | line of constant parameter through a point of a face, linked to it | compared | [sketch-auto_lines](../kernel/cases/judged/sketch-auto_lines.txt): OpenCascade 20, a formula 15 |
| Letters | everyday modelling | in a box: left, centre, right; top, middle, bottom; several lines | compared elsewhere |  |
|  |  | along an arc or a line | compared elsewhere |  |
|  |  | bold and italic fonts, spacing | compared elsewhere |  |
|  |  | along a spline or an ellipse | compared | [text_path](../kernel/cases/judged/text_path.txt): OpenCascade 10, OpenSCAD 10 |
|  |  | underlined, stretched to the length of the path, mirrored along a path | compared | [text_path](../kernel/cases/judged/text_path.txt): OpenCascade 14, OpenSCAD 14 |
|  |  | right to left and joined scripts | compared | [text_order](../kernel/cases/judged/text_order.txt): OpenCascade 14, OpenSCAD 14 |
|  |  | along lines and around corners | compared | [text_path](../kernel/cases/judged/text_path.txt): OpenCascade 3, OpenSCAD 3 |
|  |  | ligatures, pairs and accents | compared | [text_order](../kernel/cases/judged/text_order.txt): OpenCascade 4, OpenSCAD 4 |
|  |  | in a frame, aligned, long words broken | compared | [text_lines](../kernel/cases/judged/text_lines.txt): OpenCascade 8, OpenSCAD 8 |
|  |  | beside a point, several lines, tabs | compared | [text_lines](../kernel/cases/judged/text_lines.txt): OpenCascade 11, OpenSCAD 11 |
|  |  | bold, slanted and narrow by computation | compared | [text_styles](../kernel/cases/judged/text_styles.txt): OpenCascade 12, OpenSCAD 12 |
|  |  | lines under and through | compared | [text_styles](../kernel/cases/judged/text_styles.txt): OpenCascade 3, OpenSCAD 3 |
|  |  | letters below each other | compared | [text_down](../kernel/cases/judged/text_down.txt): OpenCascade 10, OpenSCAD 10 |
|  |  | fonts of every kind | compared | [text_fonts](../kernel/cases/judged/text_fonts.txt): OpenCascade 11, OpenSCAD 11 |
|  |  | raised from flat and round faces or cut into them | compared | [text_faces](../kernel/cases/judged/text_faces.txt): OpenCascade 14, OpenSCAD 14, a formula 8 |
|  |  | bent around a cylinder or cone | compared | [text_wrapped](../kernel/cases/judged/text_wrapped.txt): OpenCascade 14, OpenSCAD 14, a formula 14 |
| Drawing from a file | often wanted | SVG paths as sketch curves | compared | [mesh-files_svg](../kernel/cases/judged/mesh-files_svg.txt): OpenCascade 23, OpenSCAD 23, a formula 21 |
|  |  | DXF lines, arcs, polylines, splines as sketch curves | compared | [dxf_read](../kernel/cases/judged/dxf_read.txt): OpenCascade 29, OpenSCAD 18, a formula 28 |

## Sketch: changing curves

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Round a corner of a sketch | everyday modelling | line and line | compared elsewhere |  |
|  |  | line and arc, arc and arc | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 7, OpenSCAD 6, a formula 4 |
|  |  | beside ellipses and splines | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 8, OpenSCAD 7 |
| Bevel a corner of a sketch | often wanted | by one or two distances, by distance and angle | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 14, OpenSCAD 14, a formula 4 |
| Trim, extend and break curves | everyday modelling | trim a piece up to its neighbours: all kinds of curves | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 10, OpenSCAD 10, a formula 6 |
|  |  | extend to the next curve or to a point | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | break at crossings, split at a point | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 11, a formula 9 |
|  |  | join two curves | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 9, a formula 6 |
| Curves at a distance | everyday modelling | closed outline of lines, arcs and circles, sharp corners | compared elsewhere |  |
|  |  | open run of lines and arcs | compared | [validate-rest-sketch](../kernel/cases/judged/validate-rest-sketch.txt): OpenCascade 13, OpenSCAD 13 |
|  |  | ellipses and splines | compared | [sketch-offset](../kernel/cases/judged/sketch-offset.txt): OpenCascade 9, OpenSCAD 10, a formula 3 |
|  |  | where the outline falls apart or nothing is left | compared | [sketch-offset](../kernel/cases/judged/sketch-offset.txt), [sketch-offset-both](../kernel/cases/judged/sketch-offset-both.txt): OpenCascade 8, OpenSCAD 9, a formula 6 |
|  |  | where a side vanishes beside an arc, in an open run or opposite another | compared | [sketch-offset](../kernel/cases/judged/sketch-offset.txt), [sketch-offset-both](../kernel/cases/judged/sketch-offset-both.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | round corners | compared | [sketch-offset](../kernel/cases/judged/sketch-offset.txt): OpenCascade 7, OpenSCAD 7, a formula 5 |
|  |  | to both sides at once | compared | [sketch-offset-both](../kernel/cases/judged/sketch-offset-both.txt): OpenCascade 18, OpenSCAD 16, a formula 16 |
|  |  | sharp corners | compared | [sketch-offset](../kernel/cases/judged/sketch-offset.txt): OpenCascade 14, OpenSCAD 14, a formula 13 |
|  |  | corners that are cut | compared | [sketch-offset](../kernel/cases/judged/sketch-offset.txt): OpenCascade 5, OpenSCAD 5, a formula 3 |
|  |  | slot around a curve with flat, round and square ends | compared | [sketch-offset-around](../kernel/cases/judged/sketch-offset-around.txt): OpenCascade 28, OpenSCAD 27, a formula 26 |
| Move, copy, turn and scale curves | everyday modelling | turn and shift | compared | [by hand](../kernel/sketch/tests/shift.rs), [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 4, OpenSCAD 4 |
|  |  | copy | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 8, OpenSCAD 8 |
|  |  | scale | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 10, OpenSCAD 10 |
|  |  | mirror | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 10, OpenSCAD 9 |
| Mirror and patterns in a sketch | often wanted | mirror of curves at a line, linked | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 10, OpenSCAD 9 |
|  |  | rectangular pattern, linked | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 10, OpenSCAD 10 |
|  |  | circular pattern, linked | compared | [sketch-edit-changes](../kernel/cases/judged/sketch-edit-changes.txt): OpenCascade 10, OpenSCAD 10 |
| Edges and faces as sketch curves | everyday modelling | the outline of the face on which the sketch lies | compared elsewhere |  |
|  |  | project an edge onto the plane: lines, circles level and slanted, ellipses, splines | compared | [sketch-project_edge](../kernel/cases/judged/sketch-project_edge.txt): OpenCascade 28, a formula 18 |
|  |  | project a whole face or body, with its silhouette | compared | [sketch-project_body](../kernel/cases/judged/sketch-project_body.txt), [sketch-project_outline](../kernel/cases/judged/sketch-project_outline.txt): OpenCascade 39, OpenSCAD 17, a formula 29 |
|  |  | cut of the sketch plane through a body | compared | [sketch-project_cut](../kernel/cases/judged/sketch-project_cut.txt): OpenCascade 28, OpenSCAD 8, a formula 18 |
|  |  | take a curve of the body into the sketch as it lies in space | compared | [sketch-project_space](../kernel/cases/judged/sketch-project_space.txt): OpenCascade 11, a formula 7 |
| Curves of a sketch thrown onto a face | often wanted | along a direction | compared | [sections_along](../kernel/cases/judged/sections_along.txt): OpenCascade 23, a formula 9 |
|  |  | to the nearest point | compared | [sections_nearest](../kernel/cases/judged/sections_nearest.txt): OpenCascade 14, a formula 4 |
|  |  | wrapped around a cylinder or a cone | compared | [sections_wrap](../kernel/cases/judged/sections_wrap.txt): OpenCascade 14, a formula 12 |
| Outline of a body turned around an axis | special fields | largest outline of a turned body, for lathes | compared | [sketch-auto_spun](../kernel/cases/judged/sketch-auto_spun.txt): OpenCascade 17, OpenSCAD 16, a formula 12 |
| Find constraints by itself | special fields | proposes constraints and dimensions that fix a drawn sketch | compared | [sketch-auto_rules](../kernel/cases/judged/sketch-auto_rules.txt): OpenCascade 16, OpenSCAD 13, a formula 16 |

## Sketch: rules and dimensions

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Rules between curves | everyday modelling | coincident | compared elsewhere |  |
|  |  | collinear | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 1 |
|  |  | concentric | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 1, a formula 1 |
|  |  | equal | compared elsewhere |  |
|  |  | horizontal, vertical | compared elsewhere |  |
|  |  | points level or upright to each other | compared elsewhere |  |
|  |  | middle of a line | own test | [by hand](../kernel/sketch/tests/solver_kinds.rs) |
|  |  | parallel, perpendicular | compared elsewhere |  |
|  |  | tangent: line, circle, arc | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-tangent](../kernel/cases/judged/sketch-solver-tangent.txt): OpenCascade 1 |
|  |  | tangent: a spline at its end | compared elsewhere |  |
|  |  | smooth (same bend) between splines | own test | [by hand](../kernel/sketch/tests/solver_kinds.rs) |
|  |  | symmetric to a line | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 3 |
|  |  | polygon | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-copies](../kernel/cases/judged/sketch-solver-copies.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | offset, one or two sides | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 2 |
|  |  | rectangular and circular pattern | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-copies](../kernel/cases/judged/sketch-solver-copies.txt): OpenCascade 4, OpenSCAD 4 |
|  |  | fixed in place | compared elsewhere |  |
|  |  | a point on a spline | compared | [sketch-solver-on](../kernel/cases/judged/sketch-solver-on.txt): OpenCascade 16 |
|  |  | a circle tangent to an ellipse or a spline between its ends | compared | [sketch-solver-tangent](../kernel/cases/judged/sketch-solver-tangent.txt): OpenCascade 15, a formula 2 |
|  |  | to a face: point on a face, line on a plane, line parallel to a plane, square to a face | compared | [helpers_face](../kernel/cases/judged/helpers_face.txt): OpenCascade 14, a formula 14 |
|  |  | a line tangent to an ellipse or a spline | compared | [sketch-solver-tangent](../kernel/cases/judged/sketch-solver-tangent.txt): OpenCascade 3 |
|  |  | middle of a line, an arc, a piece of an ellipse or a spline | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 3, a formula 1 |
|  |  | smooth: equal curvature | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 3, a formula 1 |
|  |  | symmetric: splines and ellipses | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 3 |
|  |  | symmetric: an outline with a hole | compared | [sketch-solver-copies](../kernel/cases/judged/sketch-solver-copies.txt): OpenCascade 1, OpenSCAD 1 |
|  |  | same length of any two curves | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 2 |
|  |  | points at one distance from a curve | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 2 |
|  |  | perpendicular to an ellipse or a spline | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 2 |
|  |  | parallel, perpendicular, horizontal, vertical, collinear | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 7, a formula 2 |
|  |  | concentric, with a gap | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 1, a formula 1 |
|  |  | turned copy | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 1 |
|  |  | row of copies | compared | [sketch-solver-copies](../kernel/cases/judged/sketch-solver-copies.txt): OpenCascade 3, OpenSCAD 3 |
|  |  | grid of copies | compared | [sketch-solver-copies](../kernel/cases/judged/sketch-solver-copies.txt): OpenCascade 2, OpenSCAD 2 |
|  |  | ring of copies | compared | [sketch-solver-copies](../kernel/cases/judged/sketch-solver-copies.txt): OpenCascade 4, OpenSCAD 4 |
|  |  | offset of lines and arcs | compared | [sketch-solver-copies](../kernel/cases/judged/sketch-solver-copies.txt): OpenCascade 2, OpenSCAD 2 |
| Dimensions in a sketch | everyday modelling | distance: along, horizontal, vertical | compared elsewhere |  |
|  |  | distance from a line | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 1 |
|  |  | angle | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 1, a formula 1 |
|  |  | radius, diameter | compared elsewhere |  |
|  |  | the two radii of an ellipse | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 1 |
|  |  | gap between circles, distance to a tangent, diameter across an axis, distance of an offset | compared | [by hand](../kernel/sketch/tests/solver_kinds.rs), [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt), [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 3, a formula 1 |
|  |  | only measuring (driven) | own test | [by hand](../kernel/sketch/tests/solver_kinds.rs) |
|  |  | from a point or a line to a face | compared | [helpers_face](../kernel/cases/judged/helpers_face.txt): OpenCascade 11, a formula 11 |
|  |  | length of any curve | compared | [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 10, a formula 1 |
|  |  | shortest distance to a curve | compared | [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 12, a formula 1 |
|  |  | longest distance to a curve | compared | [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 3 |
|  |  | distance along any direction | compared | [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 1 |
|  |  | angle at a corner | compared | [sketch-solver-size](../kernel/cases/judged/sketch-solver-size.txt): OpenCascade 1, a formula 1 |
|  |  | diameter across an axis | compared | [sketch-solver-rule](../kernel/cases/judged/sketch-solver-rule.txt): OpenCascade 1 |
| Solving | everyday modelling | points move as little as possible until all rules hold | compared elsewhere |  |
|  |  | says what is free, said twice or contradictory | own test | [by hand](../kernel/sketch/tests/solver_known.rs) |

## Flat areas

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Areas between curves (profiles) | everyday modelling | lines | compared elsewhere |  |
|  |  | arcs and circles | compared elsewhere |  |
|  |  | ellipses | compared | [OpenCascade](../kernel/area2d/tests/occ.rs), [by hand](../kernel/area2d/tests/enclosed.rs), [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 18, OpenSCAD 13, a formula 18 |
|  |  | splines | compared elsewhere |  |
|  |  | holes in areas | compared elsewhere |  |
|  |  | several areas as one | compared elsewhere |  |
|  |  | curves beside the plane of the sketch | own test | [by hand](../kernel/sketch/tests/curves.rs) |
|  |  | the outline of a flat face as an area | compared elsewhere |  |
| Join, cut and intersect flat areas | everyday modelling | outlines of lines, arcs, ellipses, splines | own test | [by hand](../kernel/area2d/tests/join.rs) |
| Grow and shrink flat areas | everyday modelling | sharp, round and bevelled corners; areas that split or vanish; holes | compared | [sketch-offset-area](../kernel/cases/judged/sketch-offset-area.txt): OpenCascade 43, OpenSCAD 43, a formula 44 |
| Convex hull and Minkowski sum of flat areas | special fields | convex hull of areas | compared | [openscad_area_hull](../kernel/cases/judged/openscad_area_hull.txt): OpenCascade 13, OpenSCAD 14, a formula 11 |
|  |  | Minkowski sum of two areas | compared | [openscad_area_minkowski](../kernel/cases/judged/openscad_area_minkowski.txt): OpenCascade 18, OpenSCAD 18, a formula 12 |
| Middle line of an area | special fields | all places equally far from two sides (medial axis), straight roof over an outline | compared | [sketch-offset-axis](../kernel/cases/judged/sketch-offset-axis.txt), [sketch-offset-roof](../kernel/cases/judged/sketch-offset-roof.txt): OpenCascade 34, OpenSCAD 35, a formula 34 |

## Making solids

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Extrude | everyday modelling | to one side | compared | [extrude](../kernel/cases/judged/extrude.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | to two sides, or symmetric | compared elsewhere |  |
|  |  | from a plane beside the sketch | compared | [validate-rest-extrude](../kernel/cases/judged/validate-rest-extrude.txt): OpenCascade 18, OpenSCAD 18, a formula 18 |
|  |  | outline of lines | compared | [extrude](../kernel/cases/judged/extrude.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | outline with arcs or circles | compared elsewhere |  |
|  |  | outline with an ellipse | compared | [by hand](../kernel/feature/tests/extrude/curves.rs), [sketch-edit-shapes](../kernel/cases/judged/sketch-edit-shapes.txt): OpenCascade 18, OpenSCAD 13, a formula 18 |
|  |  | outline with splines | compared elsewhere |  |
|  |  | letters | compared elsewhere |  |
|  |  | several areas at once | compared elsewhere |  |
|  |  | of a face of a body | compared elsewhere |  |
|  |  | up to a flat face or plane, through everything | compared elsewhere |  |
|  |  | with a taper: lines | compared | [by hand](../kernel/feature/tests/extrude/tapers.rs), [validate-rest-extrude](../kernel/cases/judged/validate-rest-extrude.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | with a taper: arcs and circles | compared elsewhere |  |
|  |  | open outline, gives a surface | compared | [extrude](../kernel/cases/judged/extrude.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | with a taper: ellipses and splines | compared | [extrude_curves](../kernel/cases/judged/extrude_curves.txt): OpenCascade 15, OpenSCAD 15, a formula 7 |
|  |  | with a taper: sides that vanish beside an arc or meet before the end, an arc that grows beyond a circle | compared | [extrude_events](../kernel/cases/judged/extrude_events.txt): OpenCascade 16, OpenSCAD 16, a formula 11 |
|  |  | open outline with a taper | compared | [extrude_open](../kernel/cases/judged/extrude_open.txt): OpenCascade 13, OpenSCAD 10, a formula 9 |
|  |  | up to a curved face or a chain of faces, with a distance beyond it | compared | [extrude_to](../kernel/cases/judged/extrude_to.txt): OpenCascade 16, OpenSCAD 16, a formula 8 |
|  |  | up to the next body | compared | [extrude_next](../kernel/cases/judged/extrude_next.txt): OpenCascade 16, OpenSCAD 16, a formula 13 |
|  |  | thin walls along an outline, open or closed, to one or both sides | compared | [extrude_thin](../kernel/cases/judged/extrude_thin.txt): OpenCascade 15, OpenSCAD 15, a formula 12 |
|  |  | a different taper for single sides | compared | [extrude_sides](../kernel/cases/judged/extrude_sides.txt): OpenCascade 13, OpenSCAD 13, a formula 7 |
|  |  | along any direction, from a plane beside the outline, one or two sides, symmetric | compared | [extrude_way](../kernel/cases/judged/extrude_way.txt): OpenCascade 14, OpenSCAD 14, a formula 12 |
|  |  | several areas with holes in one step, areas that touch | compared | [extrude_areas](../kernel/cases/judged/extrude_areas.txt): OpenCascade 11, OpenSCAD 10, a formula 11 |
|  |  | open or closed outline as a surface, up to a face or a chain of faces | compared | [extrude_sheet](../kernel/cases/judged/extrude_sheet.txt): OpenCascade 11, OpenSCAD 9, a formula 11 |
|  |  | with twist, scale and steps | compared | [openscad_twist_layers](../kernel/cases/judged/openscad_twist_layers.txt), [openscad_twisted](../kernel/cases/judged/openscad_twisted.txt): OpenCascade 27, OpenSCAD 23, a formula 17 |
| Revolve | everyday modelling | full turn | compared | [revolve](../kernel/cases/judged/revolve.txt), [revolve_angle](../kernel/cases/judged/revolve_angle.txt), [revolve_axis](../kernel/cases/judged/revolve_axis.txt): OpenCascade 5, OpenSCAD 6, a formula 6 |
|  |  | part of a turn, one or two sides | compared | [revolve](../kernel/cases/judged/revolve.txt), [revolve_angle](../kernel/cases/judged/revolve_angle.txt): OpenCascade 11, OpenSCAD 10, a formula 10 |
|  |  | outline beside the axis | compared | [revolve](../kernel/cases/judged/revolve.txt): OpenCascade 2, OpenSCAD 2, a formula 1 |
|  |  | outline that touches the axis | compared | [revolve](../kernel/cases/judged/revolve.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | outline with arcs | compared | [by hand](../kernel/feature/tests/steps/revolved.rs), [revolve](../kernel/cases/judged/revolve.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | outline with ellipses or splines beside the axis | compared elsewhere |  |
|  |  | outline with ellipses or splines that reaches the axis | compared | [revolve_axis](../kernel/cases/judged/revolve_axis.txt): OpenCascade 8, OpenSCAD 8, a formula 9 |
|  |  | arc whose centre lies across the axis (lemon, apple) | compared | [revolve_axis](../kernel/cases/judged/revolve_axis.txt): OpenCascade 7, OpenSCAD 7, a formula 7 |
|  |  | open outline, gives a surface | compared | [revolve_sheet](../kernel/cases/judged/revolve_sheet.txt): OpenCascade 14, a formula 14 |
|  |  | up to a face | compared | [revolve_to](../kernel/cases/judged/revolve_to.txt): OpenCascade 8, OpenSCAD 5, a formula 8 |
|  |  | a flat face by less than a full turn, around one of its edges | compared | [revolve_face](../kernel/cases/judged/revolve_face.txt): OpenCascade 11, OpenSCAD 11, a formula 8 |
|  |  | outline with a hole | compared | [revolve_angle](../kernel/cases/judged/revolve_angle.txt), [revolve_axis](../kernel/cases/judged/revolve_axis.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | outline on the other side of the axis | compared | [revolve_angle](../kernel/cases/judged/revolve_angle.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | up to a plane or a point | compared | [revolve_to](../kernel/cases/judged/revolve_to.txt): OpenCascade 4, OpenSCAD 4, a formula 3 |
|  |  | up to a body | compared | [revolve_to](../kernel/cases/judged/revolve_to.txt): OpenCascade 3, OpenSCAD 2, a formula 3 |
|  |  | to both sides, each up to its own limit | compared | [revolve_to](../kernel/cases/judged/revolve_to.txt): OpenCascade 4, OpenSCAD 2, a formula 4 |
|  |  | from one limit until another | compared | [revolve_to](../kernel/cases/judged/revolve_to.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | surface body up to a limit | compared | [revolve_to](../kernel/cases/judged/revolve_to.txt): OpenCascade 4, a formula 4 |
|  |  | thin walls | compared | [revolve_thin](../kernel/cases/judged/revolve_thin.txt): OpenCascade 12, OpenSCAD 12, a formula 13 |
|  |  | outline whose plane does not hold the axis | compared | [loft-faults](../kernel/cases/judged/loft-faults.txt), [revolve_aslant](../kernel/cases/judged/revolve_aslant.txt): OpenCascade 14, OpenSCAD 1, a formula 14 |
|  |  | thin walls up to a limit | compared | [revolve_to](../kernel/cases/judged/revolve_to.txt): OpenCascade 4, OpenSCAD 4, a formula 2 |
| Sweep along a path | everyday modelling | circle along a line, an arc or a spline | compared elsewhere |  |
|  |  | any outline along a smooth path | compared | [by hand](../kernel/feature/tests/skin/sweeps.rs), [sweep_stands](../kernel/cases/judged/sweep_stands.txt): OpenCascade 3, OpenSCAD 3, a formula 1 |
|  |  | path with sharp corners, mitred | compared | [by hand](../kernel/feature/tests/skin/sweeps.rs), [sweep_corners](../kernel/cases/judged/sweep_corners.txt): OpenCascade 9, OpenSCAD 9, a formula 5 |
|  |  | outline that keeps its direction | compared | [by hand](../kernel/feature/tests/skin/sweeps.rs), [sweep_stands](../kernel/cases/judged/sweep_stands.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | outline that turns on its way | compared | [by hand](../kernel/feature/tests/skin/sweeps.rs), [sweep_turns](../kernel/cases/judged/sweep_turns.txt): OpenCascade 4, OpenSCAD 5, a formula 2 |
|  |  | outline that grows on its way | compared | [by hand](../kernel/feature/tests/skin/sweeps.rs), [sweep_turns](../kernel/cases/judged/sweep_turns.txt): OpenCascade 5, OpenSCAD 7 |
|  |  | open outline, gives a surface | compared | [by hand](../kernel/feature/tests/skin/sweeps.rs), [sweep_sheets](../kernel/cases/judged/sweep_sheets.txt): OpenCascade 12, a formula 9 |
|  |  | path with corners rounded by the outline | compared | [sweep_corners](../kernel/cases/judged/sweep_corners.txt), [sweep_turns](../kernel/cases/judged/sweep_turns.txt): OpenCascade 11, OpenSCAD 11, a formula 2 |
|  |  | path with corners and an outline that turns or grows | compared | [sweep_turns](../kernel/cases/judged/sweep_turns.txt): OpenCascade 11, OpenSCAD 16, a formula 2 |
|  |  | path with a corner beside a curve | compared | [sweep_corners](../kernel/cases/judged/sweep_corners.txt), [sweep_turns](../kernel/cases/judged/sweep_turns.txt): OpenCascade 8, OpenSCAD 9 |
|  |  | closed path that comes back turned | compared | [sweep_closed](../kernel/cases/judged/sweep_closed.txt), [sweep_stands](../kernel/cases/judged/sweep_stands.txt): OpenCascade 3, OpenSCAD 14, a formula 12 |
|  |  | along a helix (needs the helix) | compared | [sweep_stands](../kernel/cases/judged/sweep_stands.txt): OpenCascade 6, OpenSCAD 6, a formula 4 |
|  |  | guided by a second curve, stretching or not | compared | [sweep_guides](../kernel/cases/judged/sweep_guides.txt), [sweep_stands](../kernel/cases/judged/sweep_stands.txt): OpenCascade 9, OpenSCAD 20, a formula 11 |
|  |  | guided by a face (keeps its angle to it) | compared | [sweep_faces](../kernel/cases/judged/sweep_faces.txt): OpenCascade 9, OpenSCAD 14, a formula 8 |
|  |  | only a part of the path | compared | [sweep_stands](../kernel/cases/judged/sweep_stands.txt): OpenCascade 7, OpenSCAD 7, a formula 7 |
|  |  | path that touches or crosses itself: say so | compared | [sweep_crossing](../kernel/cases/judged/sweep_crossing.txt): OpenCascade 11, OpenSCAD 10, a formula 2 |
|  |  | path with corners, cut half way | compared | [sweep_corners](../kernel/cases/judged/sweep_corners.txt): OpenCascade 9, OpenSCAD 9, a formula 5 |
|  |  | outline with holes | compared | [sweep_closed](../kernel/cases/judged/sweep_closed.txt), [sweep_corners](../kernel/cases/judged/sweep_corners.txt), [sweep_faces](../kernel/cases/judged/sweep_faces.txt), [sweep_guides](../kernel/cases/judged/sweep_guides.txt), [sweep_stands](../kernel/cases/judged/sweep_stands.txt), [sweep_turns](../kernel/cases/judged/sweep_turns.txt): OpenCascade 7, OpenSCAD 9, a formula 2 |
|  |  | outline that keeps its direction on a tight bend | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | corner between an arc and a line | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt): OpenCascade 6, OpenSCAD 6 |
|  |  | outline that shrinks or turns, measured quickly | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt): OpenCascade 4, OpenSCAD 4, a formula 3 |
| Sweep of a body | special fields | the room that a moving tool passes through | compared | [sweep_solid](../kernel/cases/judged/sweep_solid.txt): OpenCascade 27, OpenSCAD 26, a formula 23 |
| Pipe | often wanted | round, square and triangular section, hollow or full, along edges and curves with corners | compared | [sweep_pipe](../kernel/cases/judged/sweep_pipe.txt): OpenCascade 21, OpenSCAD 22, a formula 17 |
|  |  | along a smooth closed spline | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | along a large helix | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | hollow, along many bends | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | along conics | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | along a curve beside a spline | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
| Loft through outlines | everyday modelling | two outlines of lines, same number of corners | compared elsewhere |  |
|  |  | two outlines, bent or different | compared | [by hand](../kernel/feature/tests/skin/faces.rs), [loft](../kernel/cases/judged/loft.txt), [loft_ends](../kernel/cases/judged/loft_ends.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | many outlines | compared elsewhere |  |
|  |  | with holes | compared | [by hand](../kernel/feature/tests/skin/cases.rs), [loft](../kernel/cases/judged/loft.txt), [loft_ends](../kernel/cases/judged/loft_ends.txt), [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | to a point at an end | compared | [by hand](../kernel/feature/tests/skin/stations.rs), [loft](../kernel/cases/judged/loft.txt), [loft_ends](../kernel/cases/judged/loft_ends.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | back to the first outline (closed) | compared | [by hand](../kernel/feature/tests/skin/cases.rs), [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | along rails | compared | [by hand](../kernel/feature/tests/skin/guides.rs), [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 2, OpenSCAD 3, a formula 3 |
|  |  | along a centre line | compared | [by hand](../kernel/feature/tests/skin/guides.rs), [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | open outlines, gives a surface | own test | [by hand](../kernel/feature/tests/skin/cases.rs) |
|  |  | rails together with holes, in a closed loft, or around a corner | compared | [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 8, OpenSCAD 9, a formula 9 |
|  |  | closed centre line | compared | [loft-faults](../kernel/cases/judged/loft-faults.txt), [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 7, OpenSCAD 5, a formula 7 |
|  |  | closed loft whose outline comes back turned to another corner | compared | [loft-faults](../kernel/cases/judged/loft-faults.txt), [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | ends that begin in a given direction or with a given strength | compared | [loft_ends](../kernel/cases/judged/loft_ends.txt): OpenCascade 11, OpenSCAD 10, a formula 11 |
|  |  | ends that go on smoothly from the faces beside them (G1, G2) | compared | [loft_ends](../kernel/cases/judged/loft_ends.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | round tip at a point | compared | [loft_ends](../kernel/cases/judged/loft_ends.txt): OpenCascade 5, OpenSCAD 4, a formula 5 |
|  |  | straight (ruled) between all outlines | compared | [loft](../kernel/cases/judged/loft.txt), [loft-faults](../kernel/cases/judged/loft-faults.txt): OpenCascade 10, OpenSCAD 11, a formula 11 |
|  |  | corners of the outlines joined by hand | compared | [loft](../kernel/cases/judged/loft.txt), [loft-faults](../kernel/cases/judged/loft-faults.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | says when the skin crosses itself between two outlines | own test | [by hand](../kernel/feature/tests/judged_loft.rs) |
|  |  | outlines with different numbers of corners | compared | [loft](../kernel/cases/judged/loft.txt), [loft-faults](../kernel/cases/judged/loft-faults.txt): OpenCascade 5, OpenSCAD 5, a formula 5 |
|  |  | an edge as the first or last section | compared | [loft](../kernel/cases/judged/loft.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | centre line around a corner | compared | [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | where a loft begins on an outline | compared | [loft-faults](../kernel/cases/judged/loft-faults.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
| Rib and web | often wanted | rib from an open line to the body, thickness to one or both sides, with depth | compared | [holes_rib](../kernel/cases/judged/holes_rib.txt): OpenCascade 15, OpenSCAD 14, a formula 12 |
|  |  | web: a net of ribs across a hollow | compared | [holes_web](../kernel/cases/judged/holes_web.txt): OpenCascade 15, OpenSCAD 15, a formula 10 |
|  |  | slot from an open line out of the body | compared | [holes_rib](../kernel/cases/judged/holes_rib.txt): OpenCascade 4, OpenSCAD 4, a formula 2 |
|  |  | around an axis, full or in part | compared | [holes_round](../kernel/cases/judged/holes_round.txt): OpenCascade 9, OpenSCAD 8, a formula 9 |
|  |  | groove around an axis, full or in part | compared | [holes_round](../kernel/cases/judged/holes_round.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
| Hole | everyday modelling | straight, to a depth, through all, up to a face | compared | [holes](../kernel/cases/judged/holes.txt): OpenCascade 17, OpenSCAD 15, a formula 12 |
|  |  | with a counterbore | compared | [holes](../kernel/cases/judged/holes.txt): OpenCascade 4, OpenSCAD 4, a formula 2 |
|  |  | with a countersink | compared | [holes](../kernel/cases/judged/holes.txt): OpenCascade 5, OpenSCAD 5, a formula 3 |
|  |  | with a drill tip of any angle | compared | [holes](../kernel/cases/judged/holes.txt): OpenCascade 5, OpenSCAD 5, a formula 2 |
|  |  | at points of a sketch, at the centre of a circle, by distances from edges | compared | [holes](../kernel/cases/judged/holes.txt): OpenCascade 5, OpenSCAD 5, a formula 3 |
|  |  | clearance and tapped holes from a table of sizes | compared | [holes](../kernel/cases/judged/holes.txt): OpenCascade 2, OpenSCAD 2. These are the bodies; the numbers of the table were not checked against the standards |
|  |  | with a leaning wall for tapered pipe threads | compared | [holes](../kernel/cases/judged/holes.txt): OpenCascade 2, OpenSCAD 2, a formula 1 |
| Thread | everyday modelling | table of sizes: ISO metric, UN, pipe, trapezoid | compared | [threads_rod](../kernel/cases/judged/threads_rod.txt): OpenCascade 10, OpenSCAD 11, a formula 11. These are the bodies; the numbers of the table were not checked against the standards |
|  |  | shown only by its data | compared | [helpers_thread](../kernel/cases/judged/helpers_thread.txt): OpenCascade 14, OpenSCAD 5, a formula 9 |
|  |  | cut into the body: outside and inside, left and right, with run-out | compared | [threads_cut](../kernel/cases/judged/threads_cut.txt): OpenCascade 20, OpenSCAD 22, a formula 23 |
|  |  | ACME, square with one and two starts, buttress, round | compared | [threads_cut](../kernel/cases/judged/threads_cut.txt), [threads_rod](../kernel/cases/judged/threads_rod.txt): OpenCascade 7, OpenSCAD 7, a formula 7 |
|  |  | a rod that is all thread, with chamfers | compared | [threads_rod](../kernel/cases/judged/threads_rod.txt): OpenCascade 6, OpenSCAD 5, a formula 6 |
|  |  | bolt in its nut with a gap for printing, cut open | compared | [threads_cut](../kernel/cases/judged/threads_cut.txt), [threads_rod](../kernel/cases/judged/threads_rod.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
| Coil | often wanted | spring with round, square or triangular section; by turns and height, turns and pitch, height and pitch; with a taper | compared | [threads_coil](../kernel/cases/judged/threads_coil.txt): OpenCascade 16, OpenSCAD 14, a formula 16 |
|  |  | flat spiral | compared | [threads_coil](../kernel/cases/judged/threads_coil.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | compression spring, open and closed, as cut and ground | compared | [sweep-faults](../kernel/cases/judged/sweep-faults.txt), [threads_spring](../kernel/cases/judged/threads_spring.txt): OpenCascade 11, OpenSCAD 12, a formula 12 |
|  |  | tension spring with hooks, torsion spring with legs | compared | [threads_spring](../kernel/cases/judged/threads_spring.txt): OpenCascade 10, OpenSCAD 10, a formula 10 |
| Emboss and engrave on a face | often wanted | on a flat face, raised or sunk | compared | [deform_emboss_flat](../kernel/cases/judged/deform_emboss_flat.txt): OpenCascade 21, OpenSCAD 20, a formula 21 |
|  |  | wrapped around a cylinder or a cone | compared | [deform_emboss_round](../kernel/cases/judged/deform_emboss_round.txt): OpenCascade 21, OpenSCAD 19, a formula 18 |
|  |  | on a free face | compared | [deform_emboss_free](../kernel/cases/judged/deform_emboss_free.txt): OpenCascade 14, OpenSCAD 13, a formula 4 |
| Screw boss | special fields | two halves with holes, ribs and rounded foot | compared | [boolean-faults-features](../kernel/cases/judged/boolean-faults-features.txt), [holes_boss](../kernel/cases/judged/holes_boss.txt): OpenCascade 21, OpenSCAD 21, a formula 13 |
| Box | everyday modelling | along any axes | compared elsewhere |  |
| Wedge | special fields | box whose upper end is smaller or shifted | compared | [basic-bodies_wedge](../kernel/cases/judged/basic-bodies_wedge.txt): OpenCascade 15, OpenSCAD 12, a formula 15 |
|  |  | upper end turned against the lower one | compared | [basic-bodies_twisted](../kernel/cases/judged/basic-bodies_twisted.txt): OpenCascade 10, OpenSCAD 7, a formula 10 |
|  |  | regular prism or pyramid | compared | [basic-bodies_pyramid](../kernel/cases/judged/basic-bodies_pyramid.txt): OpenCascade 11, OpenSCAD 8, a formula 11 |
| Cylinder and cone | everyday modelling | cylinder | compared elsewhere |  |
|  |  | cone, with or without a tip | compared elsewhere |  |
|  |  | only a slice of it by an angle | compared | [basic-bodies_cone](../kernel/cases/judged/basic-bodies_cone.txt): OpenCascade 15, OpenSCAD 9, a formula 15 |
| Ball | everyday modelling | whole | compared elsewhere |  |
|  |  | a slice or a zone of it | compared | [basic-bodies_sphere](../kernel/cases/judged/basic-bodies_sphere.txt): OpenCascade 16, OpenSCAD 11, a formula 16 |
| Ring | everyday modelling | whole | compared | [by hand](../kernel/feature/tests/steps/primitives.rs), [basic-bodies_torus](../kernel/cases/judged/basic-bodies_torus.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | a slice of it | compared | [basic-bodies_torus](../kernel/cases/judged/basic-bodies_torus.txt): OpenCascade 12, OpenSCAD 7, a formula 12 |
|  |  | a part of its tube | compared | [basic-bodies_tube](../kernel/cases/judged/basic-bodies_tube.txt): OpenCascade 10, OpenSCAD 8, a formula 10 |
| Elliptical cylinder and cone | often wanted | elliptical cylinder | compared elsewhere |  |
|  |  | elliptical cone | compared | [basic-bodies_elliptical](../kernel/cases/judged/basic-bodies_elliptical.txt): OpenCascade 12, OpenSCAD 9, a formula 12 |
| Half space | special fields | as a knife that divides a body | compared | [validate-rest-half](../kernel/cases/judged/validate-rest-half.txt): OpenCascade 32, OpenSCAD 26, a formula 23 |
|  |  | as a body of its own in a cut | compared | [basic-bodies_half](../kernel/cases/judged/basic-bodies_half.txt): OpenCascade 14, OpenSCAD 13, a formula 14 |
| Body from flat faces | everyday modelling | corners and faces given | own test | [by hand](../kernel/feature/tests/steps/sewn.rs) |
|  |  | from a table of heights | compared | [openscad_heights](../kernel/cases/judged/openscad_heights.txt): OpenCascade 11, OpenSCAD 11, a formula 11 |
|  |  | from the grey values of a picture | compared | [openscad_heights](../kernel/cases/judged/openscad_heights.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
| Body from curved faces | everyday modelling | from the exact faces and edges of a file | compared elsewhere |  |
|  |  | from single faces with outlines, sewn within a limit | compared | [by hand](../kernel/body/tests/sew.rs), [healing_sewn](../kernel/cases/judged/healing_sewn.txt): OpenCascade 7, OpenSCAD 7, a formula 7 |
|  |  | faces whose borders are divided differently: a circle beside two halves of one | compared | [sheets_stitch](../kernel/cases/judged/sheets_stitch.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | several shells from one heap of faces, with cavities | compared | [sheet-booleans-heap](../kernel/cases/judged/sheet-booleans-heap.txt): OpenCascade 16, OpenSCAD 14, a formula 16 |
|  |  | a face over almost all of a sphere, a face around both tips of a surface | compared | [step_tips](../kernel/cases/judged/step_tips.txt): OpenCascade 17, OpenSCAD 15, a formula 17 |
|  |  | smooth surface through a table of heights | compared | [openscad_heights](../kernel/cases/judged/openscad_heights.txt): OpenCascade 5, a formula 2 |
| Convex hull | often wanted | of points and of flat-faced bodies, exact | compared | [openscad_hull](../kernel/cases/judged/openscad_hull.txt): OpenCascade 9, OpenSCAD 9, a formula 4 |
|  |  | of round bodies (balls, cylinders), with exact round faces | compared | [openscad_hull](../kernel/cases/judged/openscad_hull.txt): OpenCascade 14, OpenSCAD 14, a formula 11 |
| Minkowski sum | special fields | of two flat-faced bodies | compared | [openscad_minkowski](../kernel/cases/judged/openscad_minkowski.txt): OpenCascade 11, OpenSCAD 11, a formula 6 |
|  |  | of a body with a ball (same as an offset with round edges) | compared | [openscad_minkowski](../kernel/cases/judged/openscad_minkowski.txt): OpenCascade 10, OpenSCAD 10, a formula 7 |
| Outline carried around another outline | special fields | frame of one cross-section around any flat outline, corners closed | compared | [sweep_evolved](../kernel/cases/judged/sweep_evolved.txt): OpenCascade 26, OpenSCAD 26, a formula 21 |
| Mould around a part | often wanted | parting lines of a part | compared | [draft_parting](../kernel/cases/judged/draft_parting.txt): OpenCascade 13, OpenSCAD 11, a formula 13 |
|  |  | block divided into its two halves around a part | compared | [boolean-faults-joins](../kernel/cases/judged/boolean-faults-joins.txt), [draft_mould](../kernel/cases/judged/draft_mould.txt): OpenCascade 23, OpenSCAD 21, a formula 23 |
|  |  | parting line and surface that go up and down | compared | [draft_mould](../kernel/cases/judged/draft_mould.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | along a surface of one's own | compared | [draft_mould](../kernel/cases/judged/draft_mould.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | larger by the shrinkage, evenly or not | compared | [draft_shrink](../kernel/cases/judged/draft_shrink.txt): OpenCascade 16, OpenSCAD 14, a formula 15 |
| Snap hook and its window | often wanted | hook with its bending strain | compared | [holes_snap](../kernel/cases/judged/holes_snap.txt): OpenCascade 10, OpenSCAD 9, a formula 2 |
|  |  | window for the catch of a hook | compared | [holes_snap](../kernel/cases/judged/holes_snap.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
| Lip and groove | often wanted | lip along a rim | compared | [holes_lip](../kernel/cases/judged/holes_lip.txt): OpenCascade 11, OpenSCAD 11, a formula 4 |
|  |  | groove for a lip, with clearance | compared | [holes_lip](../kernel/cases/judged/holes_lip.txt): OpenCascade 4, OpenSCAD 4, a formula 2 |
| Rest: flat place on a round body | often wanted | flat place on a round body | compared | [boolean-faults-features](../kernel/cases/judged/boolean-faults-features.txt), [holes_rest](../kernel/cases/judged/holes_rest.txt): OpenCascade 7, OpenSCAD 7, a formula 3 |
|  |  | flat place on a thin wall, equally thick | compared | [holes_rest](../kernel/cases/judged/holes_rest.txt): OpenCascade 9, OpenSCAD 9, a formula 5 |
| Field of openings | often wanted | round holes in rows | compared | [holes_grille](../kernel/cases/judged/holes_grille.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | six-sided holes in a round field | compared | [holes_grille](../kernel/cases/judged/holes_grille.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | square holes, every second row shifted | compared | [holes_grille](../kernel/cases/judged/holes_grille.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | slots, turned | compared | [holes_grille](../kernel/cases/judged/holes_grille.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
| Change the shape of a body | everyday modelling | bend around an axis | compared | [deform_bend](../kernel/cases/judged/deform_bend.txt): OpenCascade 17, OpenSCAD 16, a formula 17 |
|  |  | twist | compared | [deform_twist](../kernel/cases/judged/deform_twist.txt): OpenCascade 16, OpenSCAD 15, a formula 16 |
|  |  | taper | compared | [deform_taper](../kernel/cases/judged/deform_taper.txt): OpenCascade 15, OpenSCAD 14, a formula 15 |
|  |  | stretch a middle part | compared | [deform_stretch](../kernel/cases/judged/deform_stretch.txt): OpenCascade 16, OpenSCAD 14, a formula 16 |
|  |  | move with a net of control points | compared | [deform_net](../kernel/cases/judged/deform_net.txt): OpenCascade 16, OpenSCAD 15, a formula 16 |
|  |  | lay a flat relief around a face | compared | [deform_wrap](../kernel/cases/judged/deform_wrap.txt): OpenCascade 21, OpenSCAD 19, a formula 13 |

## Rounding, bevelling, hollowing

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Round edges | everyday modelling | straight edge between flat faces, outer | compared | [fillet](../kernel/cases/judged/fillet.txt): OpenCascade 1, a formula 1 |
|  |  | straight edge, inner (adds material) | compared elsewhere |  |
|  |  | straight edge beside bent faces | compared elsewhere |  |
|  |  | circle: rim of a pin or hole | compared | [fillet](../kernel/cases/judged/fillet.txt): OpenCascade 1, a formula 1 |
|  |  | ellipse, or edge between two round faces | compared | [by hand](../kernel/feature/tests/edges/rounds.rs), [roundings-rules_chord](../kernel/cases/judged/roundings-rules_chord.txt): OpenSCAD 1, a formula 1 |
|  |  | spline edge | own test | [by hand](../kernel/feature/tests/edges/rounds.rs) |
|  |  | chain of edges that go on into each other | compared | [by hand](../kernel/feature/tests/edges/rounds.rs), [roundings](../kernel/cases/judged/roundings.txt): OpenCascade 3, a formula 2 |
|  |  | two roundings that meet in a mitre | compared | [by hand](../kernel/feature/tests/edges/rounds.rs), [roundings-rules_edges](../kernel/cases/judged/roundings-rules_edges.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | corner of three, same radius, ball | compared | [by hand](../kernel/feature/tests/edges/balls.rs), [fillet](../kernel/cases/judged/fillet.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | outer edge that goes on as an inner one, both rounded flat | compared | [by hand](../kernel/feature/tests/edges/corners.rs), [roundings](../kernel/cases/judged/roundings.txt): OpenCascade 11, a formula 9 |
|  |  | corner of three with different radii | compared | [roundings](../kernel/cases/judged/roundings.txt): OpenCascade 9, OpenSCAD 6, a formula 9 |
|  |  | corner of three beside a round face, or with a very sharp angle | compared | [roundings-corners_balls](../kernel/cases/judged/roundings-corners_balls.txt): OpenCascade 20, OpenSCAD 19, a formula 18 |
|  |  | corner of three as a soft patch (setback) | own test | [by hand](../kernel/feature/tests/edges/corners/setback.rs) |
|  |  | one rounding that ends in a corner of four or more faces | compared | [roundings-corners](../kernel/cases/judged/roundings-corners.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | radius that changes along the edge: two ends, several places | compared | [roundings](../kernel/cases/judged/roundings.txt): OpenCascade 10, OpenSCAD 4, a formula 10 |
|  |  | as wide as a given chord instead of a radius | compared | [roundings-rules_chord](../kernel/cases/judged/roundings-rules_chord.txt): OpenCascade 11, OpenSCAD 12, a formula 12 |
|  |  | same bend as the neighbours (G2) | own test | [by hand](../kernel/feature/tests/edges/corners/bend.rs) |
|  |  | different radii on edges that go on into each other | compared | [roundings-corners_arcs](../kernel/cases/judged/roundings-corners_arcs.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | radius larger than that of the corner around which it runs | compared | [roundings](../kernel/cases/judged/roundings.txt): OpenCascade 10, OpenSCAD 10, a formula 10 |
|  |  | rounding wide enough to cover a whole face beside it, or a hole in it | compared | [roundings-wide](../kernel/cases/judged/roundings-wide.txt): OpenCascade 33, OpenSCAD 33, a formula 33 |
|  |  | the ball runs into another part of the body, over a corner of it or into a narrow hollow | compared | [roundings-wide](../kernel/cases/judged/roundings-wide.txt): OpenCascade 21, OpenSCAD 21, a formula 21 |
|  |  | end where one face beside the edge goes on into another, or in a face along the edge | compared | [roundings-corners_arcs](../kernel/cases/judged/roundings-corners_arcs.txt): OpenCascade 5, OpenSCAD 5, a formula 5 |
|  |  | beside an almost flat cone, or a face that turns or bends away along the edge | compared | [roundings-wide_branch](../kernel/cases/judged/roundings-wide_branch.txt), [roundings-wide_more](../kernel/cases/judged/roundings-wide_more.txt): OpenCascade 21, OpenSCAD 21, a formula 23 |
|  |  | arc whose rounding ends in a slanted face | compared | [roundings-corners_arcs](../kernel/cases/judged/roundings-corners_arcs.txt): OpenCascade 14, OpenSCAD 14, a formula 14 |
|  |  | edges that branch | compared | [roundings-wide_branch](../kernel/cases/judged/roundings-wide_branch.txt): OpenCascade 2, OpenSCAD 11, a formula 13 |
|  |  | chain that is outer in one part and inner in another | compared | [roundings](../kernel/cases/judged/roundings.txt): OpenCascade 11, a formula 9 |
|  |  | edge that is almost smooth or almost a knife | compared | [roundings-wide_more](../kernel/cases/judged/roundings-wide_more.txt): OpenCascade 16, OpenSCAD 15, a formula 16 |
|  |  | without the edges that go on from it (tangent chain switched off) | compared | [roundings-rules_chain](../kernel/cases/judged/roundings-rules_chain.txt): OpenCascade 14, OpenSCAD 14, a formula 14 |
| Round between faces | often wanted | a whole face becomes round (full round) | compared | [roundings-rules_full](../kernel/cases/judged/roundings-rules_full.txt): OpenCascade 16, OpenSCAD 16, a formula 16 |
|  |  | between two faces that do not touch | compared | [roundings-rules_between](../kernel/cases/judged/roundings-rules_between.txt): OpenCascade 13, OpenSCAD 13, a formula 13 |
|  |  | all edges by a rule: of a face, between faces, all outer or inner ones | compared | [roundings-rules_edges](../kernel/cases/judged/roundings-rules_edges.txt): OpenCascade 11, OpenSCAD 11, a formula 11 |
| Bevel edges | everyday modelling | same distance on both sides, straight edge | compared elsewhere |  |
|  |  | circle: rim of a pin or hole | compared elsewhere |  |
|  |  | two distances | compared elsewhere |  |
|  |  | distance and angle | compared | [by hand](../kernel/feature/tests/edges/bevels.rs), [bevels_curves](../kernel/cases/judged/bevels_curves.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | chain of edges that go on into each other | compared elsewhere |  |
|  |  | corner of three, flat faces | compared | [by hand](../kernel/feature/tests/edges/bevels.rs), [bevels_corners](../kernel/cases/judged/bevels_corners.txt): OpenCascade 3, OpenSCAD 3, a formula 2 |
|  |  | two bevels that meet in a mitre | compared elsewhere |  |
|  |  | along an ellipse or a spline | compared | [bevels_curves](../kernel/cases/judged/bevels_curves.txt), [bevels_ends](../kernel/cases/judged/bevels_ends.txt), [bevels_knots](../kernel/cases/judged/bevels_knots.txt), [bevels_sizes](../kernel/cases/judged/bevels_sizes.txt): OpenCascade 38, OpenSCAD 38, a formula 30 |
|  |  | beside a face that bends away from the edge, beside a flat cone | compared | [bevels_beside](../kernel/cases/judged/bevels_beside.txt): OpenCascade 12, OpenSCAD 14, a formula 14 |
|  |  | corner of three with a round face | compared | [bevels_corners](../kernel/cases/judged/bevels_corners.txt), [bevels_knots](../kernel/cases/judged/bevels_knots.txt): OpenCascade 7, OpenSCAD 7 |
|  |  | end at a round wall, along an arc in a slanted face, or in a corner of four or more faces | compared | [bevels_ends](../kernel/cases/judged/bevels_ends.txt), [bevels_knots](../kernel/cases/judged/bevels_knots.txt): OpenCascade 15, OpenSCAD 15 |
|  |  | corner kinds: mitre, soft patch | compared | [bevels_corners](../kernel/cases/judged/bevels_corners.txt), [bevels_knots](../kernel/cases/judged/bevels_knots.txt): OpenCascade 13, OpenSCAD 13, a formula 9 |
|  |  | different sizes on edges that go on into each other | compared | [bevels_knots](../kernel/cases/judged/bevels_knots.txt), [bevels_sizes](../kernel/cases/judged/bevels_sizes.txt): OpenCascade 14, OpenSCAD 14, a formula 13 |
| Hollow out | everyday modelling | flat faces, one or more openings | compared | [shell](../kernel/cases/judged/shell.txt): OpenCascade 3, OpenSCAD 4, a formula 4 |
|  |  | round faces: cylinder, cone, ball, ring | compared | [shell](../kernel/cases/judged/shell.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | spline faces | compared | [shell](../kernel/cases/judged/shell.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | inwards, outwards, both | compared | [shell](../kernel/cases/judged/shell.txt): OpenCascade 3, OpenSCAD 4, a formula 4 |
|  |  | a different thickness for single faces | compared | [shell](../kernel/cases/judged/shell.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | no opening (closed hollow) | compared | [shell](../kernel/cases/judged/shell.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | roundings that vanish inside | compared | [shell](../kernel/cases/judged/shell.txt): OpenCascade 3, OpenSCAD 3, a formula 2 |
|  |  | faces that vanish inside, corners of four faces that fall apart | compared | [walls_vanish](../kernel/cases/judged/walls_vanish.txt): OpenCascade 21, OpenSCAD 21, a formula 21 |
|  |  | round outer edges | compared | [walls_round](../kernel/cases/judged/walls_round.txt): OpenCascade 14, OpenSCAD 14, a formula 9 |
| Slant faces | often wanted | flat faces around a fixed plane, one angle | compared | [draft](../kernel/cases/judged/draft.txt): OpenCascade 18, OpenSCAD 18, a formula 18 |
|  |  | cylinders and cones | compared | [draft](../kernel/cases/judged/draft.txt): OpenCascade 10, OpenSCAD 10, a formula 10 |
|  |  | two angles on both sides of a parting line | compared | [draft](../kernel/cases/judged/draft.txt): OpenCascade 7, OpenSCAD 7, a formula 7 |
|  |  | with the faces that go on from them | compared | [draft](../kernel/cases/judged/draft.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | roundings beside a wall that keep their radius | compared | [draft_follow](../kernel/cases/judged/draft_follow.txt): OpenCascade 13, OpenSCAD 12, a formula 11 |
|  |  | around an edge | compared | [draft_edge](../kernel/cases/judged/draft_edge.txt): OpenCascade 11, OpenSCAD 11, a formula 11 |
|  |  | round walls, with a plane or a pull at a slope | compared | [draft_slope](../kernel/cases/judged/draft_slope.txt): OpenCascade 13, OpenSCAD 12, a formula 13 |
| Round all edges of a body at once | special fields | every outer edge and corner, as rolled over by a ball | compared | [roundings-rules_all](../kernel/cases/judged/roundings-rules_all.txt): OpenCascade 20, OpenSCAD 19, a formula 20 |

## Joining and cutting

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Join, cut, intersect | everyday modelling | join, flat faces | compared elsewhere |  |
|  |  | cut, flat faces | compared | [cut](../kernel/cases/judged/cut.txt): OpenCascade 3, OpenSCAD 3, a formula 1 |
|  |  | intersect, flat faces | compared elsewhere |  |
|  |  | join, round faces | compared | [boolean-faults-joins](../kernel/cases/judged/boolean-faults-joins.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | cut, round faces | compared | [cut](../kernel/cases/judged/cut.txt): OpenCascade 2, OpenSCAD 2, a formula 1 |
|  |  | intersect, round faces | compared | [boolean-faults-parts](../kernel/cases/judged/boolean-faults-parts.txt): OpenCascade 8, OpenSCAD 3, a formula 4 |
|  |  | join, spline faces | compared | [boolean-faults-parts](../kernel/cases/judged/boolean-faults-parts.txt): OpenCascade 5, OpenSCAD 5, a formula 5 |
|  |  | cut, spline faces | compared elsewhere |  |
|  |  | intersect, spline faces | compared elsewhere |  |
|  |  | faces that lie on each other | compared | [OpenSCAD](../kernel/cases), [boolean-faults-parts](../kernel/cases/judged/boolean-faults-parts.txt), [boolean-trials](../kernel/cases/judged/boolean-trials.txt): OpenCascade 5, OpenSCAD 5, a formula 4 |
|  |  | round faces that touch or share a surface | compared | [by hand](../kernel/body/tests/solid/contact.rs), [boolean-faults-joins](../kernel/cases/judged/boolean-faults-joins.txt), [boolean-faults-parts](../kernel/cases/judged/boolean-faults-parts.txt), [boolean-trials](../kernel/cases/judged/boolean-trials.txt), [boolean-trials-more](../kernel/cases/judged/boolean-trials-more.txt), [sheet-booleans-cells](../kernel/cases/judged/sheet-booleans-cells.txt): OpenCascade 28, OpenSCAD 27, a formula 20 |
|  |  | many tools at once | compared | [boolean-faults-joins](../kernel/cases/judged/boolean-faults-joins.txt): OpenCascade 2, OpenSCAD 2, a formula 1 |
|  |  | tool that is kept | compared elsewhere |  |
|  |  | hollow bodies, bodies that fall apart | compared | [OpenSCAD](../kernel/cases), [cut](../kernel/cases/judged/cut.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | slivers thinner than about 0.00001 mm in single places | compared | [boolean-trials-more](../kernel/cases/judged/boolean-trials-more.txt): OpenCascade 12, a formula 12 |
|  |  | surface bodies with each other and with solids | compared | [boolean-faults](../kernel/cases/judged/boolean-faults.txt), [sheet-booleans-boolean](../kernel/cases/judged/sheet-booleans-boolean.txt): OpenCascade 77, OpenSCAD 28, a formula 70 |
|  |  | join, two or many bodies | compared | [boolean-faults-joins](../kernel/cases/judged/boolean-faults-joins.txt), [boolean-trials](../kernel/cases/judged/boolean-trials.txt): OpenCascade 13, OpenSCAD 12, a formula 12 |
|  |  | cut, by one or many bodies | compared | [boolean-trials](../kernel/cases/judged/boolean-trials.txt): OpenCascade 14, OpenSCAD 10, a formula 12 |
|  |  | intersect, two or many bodies | compared | [boolean-trials](../kernel/cases/judged/boolean-trials.txt): OpenCascade 14, OpenSCAD 12, a formula 9 |
|  |  | cut, several bodies at once | compared | [boolean-trials-more](../kernel/cases/judged/boolean-trials-more.txt): OpenCascade 10, OpenSCAD 6, a formula 8 |
|  |  | nearness given by the user | compared | [boolean-trials-more](../kernel/cases/judged/boolean-trials-more.txt): OpenCascade 11, a formula 10 |
|  |  | which face came from which | compared | [boolean-trials-more](../kernel/cases/judged/boolean-trials-more.txt): OpenCascade 12, a formula 12 |
|  |  | bodies that touch in a line or a point | compared | [boolean-faults-parts](../kernel/cases/judged/boolean-faults-parts.txt), [boolean-trials-more](../kernel/cases/judged/boolean-trials-more.txt): OpenCascade 10, OpenSCAD 1, a formula 11 |
| Divide a body | everyday modelling | by a plane | compared elsewhere |  |
|  |  | by a surface that reaches through | compared | [OpenSCAD](../kernel/cases), [sheet-booleans-split-body](../kernel/cases/judged/sheet-booleans-split-body.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | by a solid | compared | [OpenSCAD](../kernel/cases), [by hand](../kernel/feature/tests/steps/splits.rs), [sheet-booleans-split-body](../kernel/cases/judged/sheet-booleans-split-body.txt): OpenCascade 2, OpenSCAD 1, a formula 2 |
|  |  | by a surface that ends inside and is made longer | compared | [boolean-faults-features](../kernel/cases/judged/boolean-faults-features.txt), [sheet-booleans-split-body](../kernel/cases/judged/sheet-booleans-split-body.txt): OpenCascade 39, OpenSCAD 23, a formula 36 |
|  |  | a surface body by a plane or another surface | compared | [sheets_split](../kernel/cases/judged/sheets_split.txt): OpenCascade 12, OpenSCAD 12, a formula 11 |
|  |  | by several surfaces that divide it only together | compared | [sheet-booleans-split-body](../kernel/cases/judged/sheet-booleans-split-body.txt): OpenCascade 13, OpenSCAD 12, a formula 12 |
| Divide faces | often wanted | along a curve on the face | compared | [boolean-faults-features](../kernel/cases/judged/boolean-faults-features.txt), [sheet-booleans-split-face](../kernel/cases/judged/sheet-booleans-split-face.txt): OpenCascade 17, OpenSCAD 14, a formula 17 |
|  |  | by a plane, a surface or a sketch thrown onto it | compared | [sheet-booleans-split-face](../kernel/cases/judged/sheet-booleans-split-face.txt): OpenCascade 17, OpenSCAD 16, a formula 15 |
|  |  | along the silhouette seen from a direction | compared | [draft_silhouette](../kernel/cases/judged/draft_silhouette.txt): OpenCascade 14, OpenSCAD 12, a formula 16 |
| Curve in which two bodies cross | everyday modelling | of two surfaces, a curve and a surface, two curves | compared | [validate-rest-crossing](../kernel/cases/judged/validate-rest-crossing.txt): OpenCascade 48, a formula 36 |
|  |  | of two whole bodies, as chains of exact curves | compared | [sections_curve](../kernel/cases/judged/sections_curve.txt): OpenCascade 18, a formula 7 |
|  |  | plane through a body, as flat areas with holes | compared | [sections_plane_curves](../kernel/cases/judged/sections_plane_curves.txt), [sections_view](../kernel/cases/judged/sections_view.txt): OpenCascade 32, OpenSCAD 20, a formula 17 |
| Where two bodies touch | often wanted | common part of their faces, as a surface | compared | [by hand](../kernel/body/tests/solid/touching.rs), [boolean-faults-parts](../kernel/cases/judged/boolean-faults-parts.txt), [sheet-booleans-shared](../kernel/cases/judged/sheet-booleans-shared.txt): OpenCascade 28, OpenSCAD 24, a formula 28 |
| All pieces that several bodies divide each other into | often wanted | every cell between bodies, to pick some of them | compared | [boolean-faults](../kernel/cases/judged/boolean-faults.txt), [sheet-booleans-cells](../kernel/cases/judged/sheet-booleans-cells.txt): OpenCascade 49, OpenSCAD 42, a formula 37 |
|  |  | closed rooms between surfaces and planes become solids (boundary fill) | compared | [sheet-booleans-fill](../kernel/cases/judged/sheet-booleans-fill.txt): OpenCascade 21, OpenSCAD 16, a formula 21 |
|  |  | two materials with a wall between them | compared | [sheet-booleans-cells](../kernel/cases/judged/sheet-booleans-cells.txt): OpenCascade 12, OpenSCAD 10, a formula 10 |
|  |  | curves divided by solids, surface bodies and each other | compared | [sheet-booleans-curves](../kernel/cases/judged/sheet-booleans-curves.txt): OpenCascade 31, OpenSCAD 4, a formula 25 |
| Bodies that repeat or share their faces | special fields | cut so that copies fit without a gap | compared | [mesh-parts-periodic](../kernel/cases/judged/mesh-parts-periodic.txt), [mesh-parts-repeat](../kernel/cases/judged/mesh-parts-repeat.txt): OpenCascade 30, OpenSCAD 29, a formula 27 |
|  |  | neighbours that share one common face, for simulation | compared | [sheet-booleans-shared](../kernel/cases/judged/sheet-booleans-shared.txt): OpenCascade 20, OpenSCAD 16, a formula 20 |

## Pulling and repairing faces

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Which face became which | everyday modelling | faces known again by their surface | compared elsewhere |  |
|  |  | for every step a list: new, changed and lost faces and edges, by number | compared | [history_changes](../kernel/cases/judged/history_changes.txt): OpenCascade 16, a formula 16 |
| Push and pull faces | everyday modelling | flat faces, neighbours follow | compared | [faces](../kernel/cases/judged/faces.txt): OpenCascade 22, OpenSCAD 20, a formula 18 |
|  |  | round faces: a hole becomes wider, a rounding gets another radius | compared | [faces](../kernel/cases/judged/faces.txt): OpenCascade 16, OpenSCAD 13, a formula 14 |
|  |  | free faces | compared | [faces](../kernel/cases/judged/faces.txt): OpenCascade 10, OpenSCAD 10, a formula 8 |
| Move and turn faces | often wanted | faces shifted or turned, neighbours follow | compared | [faces](../kernel/cases/judged/faces.txt): OpenCascade 16, OpenSCAD 13, a formula 10 |
| Replace a face | special fields | by a plane, a face or a surface body, neighbours follow | compared | [faces](../kernel/cases/judged/faces.txt): OpenCascade 13, OpenSCAD 13, a formula 10 |
| Take faces away and close the gap | everyday modelling | holes, pockets, bosses | compared | [faces](../kernel/cases/judged/faces.txt): OpenCascade 17, OpenSCAD 17, a formula 17 |
|  |  | roundings and bevels | compared | [faces](../kernel/cases/judged/faces.txt): OpenCascade 15, OpenSCAD 15, a formula 15 |
|  |  | without closing: gives a surface body | compared | [sheets_delete](../kernel/cases/judged/sheets_delete.txt): OpenCascade 11, OpenSCAD 9, a formula 11 |
| One face out of several on the same surface | everyday modelling | after joining and cutting, by itself | compared elsewhere |  |
|  |  | neighbours on different surfaces become one free surface within a tolerance | compared | [self-crossing_merge](../kernel/cases/judged/self-crossing_merge.txt): OpenCascade 23, OpenSCAD 14, a formula 22 |
| Recognise holes, roundings and pockets of a foreign body | special fields | lists of holes, roundings, bevels, pockets with their sizes | compared | [analysis_find](../kernel/cases/judged/analysis_find.txt): OpenCascade 20, a formula 20 |
| Repair a damaged body from a file | often wanted | order and direction of edges, missing seams, gaps in outlines | compared | [healing_outlines](../kernel/cases/judged/healing_outlines.txt), [healing_sewn](../kernel/cases/judged/healing_sewn.txt): OpenCascade 32, OpenSCAD 32, a formula 32 |
|  |  | faces that look the wrong way | compared | [healing_turned](../kernel/cases/judged/healing_turned.txt): OpenCascade 17, OpenSCAD 17, a formula 17 |
|  |  | edges and faces that are too small | compared | [healing_small](../kernel/cases/judged/healing_small.txt): OpenCascade 14, OpenSCAD 14, a formula 14 |
|  |  | outlines that cross themselves | compared | [healing_crossed](../kernel/cases/judged/healing_crossed.txt): OpenCascade 14, OpenSCAD 14, a formula 14 |
| Is a body valid | everyday modelling | closed, every edge with two faces | compared elsewhere |  |
|  |  | edges that lie beside their faces | compared | [validate-rest-inside](../kernel/cases/judged/validate-rest-inside.txt): OpenCascade 5, a formula 2 |
|  |  | a body that crosses itself | compared | [self-crossing](../kernel/cases/judged/self-crossing.txt): OpenCascade 24, OpenSCAD 9, a formula 24 |
|  |  | small faces, short edges, open borders as a list | compared | [analysis_weak](../kernel/cases/judged/analysis_weak.txt): OpenCascade 13, a formula 8 |
| Other form of the same body | special fields | all faces as NURBS or Bezier patches | compared | [convert_divided](../kernel/cases/judged/convert_divided.txt): OpenCascade 4, a formula 4 |
|  |  | faces divided by angle, area, at a seam or at a kink | compared | [convert_whole](../kernel/cases/judged/convert_whole.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | NURBS faces recognised as planes, cylinders, cones, balls, rings | compared | [convert_whole](../kernel/cases/judged/convert_whole.txt): OpenCascade 9, OpenSCAD 9, a formula 8 |
| Take faces away and leave the gap | often wanted | faces taken away without closing the gap, leaves a surface body | compared | [faces](../kernel/cases/judged/faces.txt): OpenCascade 11, a formula 11 |

## Surfaces

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Close a border with a surface | often wanted | flat border, any outline | compared | [sheets_patch](../kernel/cases/judged/sheets_patch.txt): OpenCascade 8, OpenSCAD 6, a formula 9 |
|  |  | three or four bent sides | compared | [surfaces_coons](../kernel/cases/judged/surfaces_coons.txt): OpenCascade 15, OpenSCAD 13, a formula 13 |
|  |  | any number of sides, smooth, touching the neighbours (G0, G1, G2) | compared | [surfaces_fill](../kernel/cases/judged/surfaces_fill.txt): OpenCascade 14, OpenSCAD 11, a formula 14 |
|  |  | also through given points and curves inside | compared | [surfaces_fill](../kernel/cases/judged/surfaces_fill.txt): OpenCascade 4, OpenSCAD 2, a formula 4 |
|  |  | three or four sides in no plane | compared | [sheets_patch](../kernel/cases/judged/sheets_patch.txt): OpenCascade 3, a formula 3 |
|  |  | a free border of a surface body, going on from it | compared | [sheets_patch](../kernel/cases/judged/sheets_patch.txt): OpenCascade 6, OpenSCAD 1, a formula 6 |
| Ruled surface | often wanted | between two curves | compared | [sheets_ruled](../kernel/cases/judged/sheets_ruled.txt), [surfaces_ruled](../kernel/cases/judged/surfaces_ruled.txt): OpenCascade 20, OpenSCAD 12, a formula 15 |
|  |  | from an edge: along its face, square to it, in a direction, at an angle | compared | [sheets_ruled](../kernel/cases/judged/sheets_ruled.txt): OpenCascade 21, OpenSCAD 16, a formula 22 |
| Surface at a distance | everyday modelling | flat and round faces, several that meet | compared | [shell_offset](../kernel/cases/judged/shell_offset.txt): OpenCascade 6, OpenSCAD 6, a formula 7 |
|  |  | spline faces | compared | [shell_offset](../kernel/cases/judged/shell_offset.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | borders that come to a sharp edge at a slant | compared | [walls_slant](../kernel/cases/judged/walls_slant.txt): OpenCascade 12, OpenSCAD 12, a formula 12 |
| Thicken a surface to a solid | everyday modelling | one side, both sides | compared | [shell_thicken](../kernel/cases/judged/shell_thicken.txt), [thicken-faults](../kernel/cases/judged/thicken-faults.txt): OpenCascade 21, OpenSCAD 22, a formula 22 |
|  |  | closed or open sheets of several free faces with sharp folds | compared | [shell_thicken](../kernel/cases/judged/shell_thicken.txt), [thicken-faults](../kernel/cases/judged/thicken-faults.txt): OpenCascade 22, OpenSCAD 22, a formula 22 |
| Make a surface larger | everyday modelling | in its own shape, or straight on | compared | [shell_extend](../kernel/cases/judged/shell_extend.txt): OpenCascade 9, OpenSCAD 6, a formula 9 |
|  |  | up to a given face | compared | [walls_reach](../kernel/cases/judged/walls_reach.txt): OpenCascade 11, OpenSCAD 11, a formula 11 |
| Trim and untrim a surface | everyday modelling | trim by a plane, a surface, a body or a sketch, and pick the pieces | compared | [boolean-faults-features](../kernel/cases/judged/boolean-faults-features.txt), [sheets_trim](../kernel/cases/judged/sheets_trim.txt): OpenCascade 40, OpenSCAD 36, a formula 35 |
|  |  | take away holes and outer borders (untrim) | compared | [sheets_untrim](../kernel/cases/judged/sheets_untrim.txt): OpenCascade 13, OpenSCAD 14, a formula 14 |
|  |  | cut by several solids, together or in turn | compared | [sheets_cut](../kernel/cases/judged/sheets_cut.txt): OpenCascade 23, OpenSCAD 23, a formula 21 |
| Sew surfaces together and take them apart | everyday modelling | to a closed solid, within a limit | compared | [by hand](../kernel/body/tests/sew.rs), [sheets_stitch](../kernel/cases/judged/sheets_stitch.txt): OpenCascade 3, OpenSCAD 4, a formula 4 |
|  |  | to an open surface body | compared | [sheets_stitch](../kernel/cases/judged/sheets_stitch.txt): OpenCascade 4, OpenSCAD 1, a formula 4 |
|  |  | single faces out of a body (unstitch) | compared | [sheets_unstitch](../kernel/cases/judged/sheets_unstitch.txt): OpenCascade 15, OpenSCAD 14, a formula 16 |
| Turn a surface around | often wanted | the other side becomes the front | compared | [sheets_reverse](../kernel/cases/judged/sheets_reverse.txt): OpenCascade 11, a formula 11 |
| Surface through points or curves | everyday modelling | through a grid of points, open or closed | compared | [OpenCascade](../kernel/geom/tests/grid.rs), [surfaces_points](../kernel/cases/judged/surfaces_points.txt): OpenCascade 5, OpenSCAD 3, a formula 5 |
|  |  | near a function | own test | [by hand](../kernel/geom/tests/grid.rs) |
|  |  | through a net of curves (Gordon) | compared | [surfaces_net](../kernel/cases/judged/surfaces_net.txt): OpenCascade 12, OpenSCAD 11, a formula 12 |
|  |  | near points without an order, within a tolerance | compared | [surfaces_points](../kernel/cases/judged/surfaces_points.txt): OpenCascade 12, OpenSCAD 9, a formula 12 |

## Patterns and places

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Pattern in rows | everyday modelling | one direction | compared | [by hand](../kernel/feature/tests/steps/moves.rs), [patterns_row](../kernel/cases/judged/patterns_row.txt): OpenCascade 11, OpenSCAD 11, a formula 7 |
|  |  | two directions | compared elsewhere |  |
|  |  | symmetric, odd number | compared | [by hand](../kernel/feature/tests/steps/moves.rs), [patterns_row](../kernel/cases/judged/patterns_row.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | symmetric, even number | compared | [patterns_row](../kernel/cases/judged/patterns_row.txt): OpenCascade 4, OpenSCAD 4, a formula 3 |
|  |  | single copies left out | compared | [patterns_features](../kernel/cases/judged/patterns_features.txt), [patterns_row](../kernel/cases/judged/patterns_row.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | of features and of faces instead of bodies | compared | [patterns_faces](../kernel/cases/judged/patterns_faces.txt), [patterns_features](../kernel/cases/judged/patterns_features.txt): OpenCascade 35, OpenSCAD 35, a formula 31 |
|  |  | two directions at any angle | compared | [patterns_row](../kernel/cases/judged/patterns_row.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | three directions in space | compared | [patterns_row](../kernel/cases/judged/patterns_row.txt): OpenCascade 4, OpenSCAD 4, a formula 3 |
|  |  | by total length | compared | [patterns_row](../kernel/cases/judged/patterns_row.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
| Pattern around an axis | everyday modelling | full turn, part of a turn, symmetric | compared elsewhere |  |
|  |  | copies that keep their direction | compared | [patterns_circle](../kernel/cases/judged/patterns_circle.txt): OpenCascade 5, OpenSCAD 5, a formula 4 |
|  |  | of features and of faces instead of bodies | compared | [patterns_faces](../kernel/cases/judged/patterns_faces.txt), [patterns_features](../kernel/cases/judged/patterns_features.txt): OpenCascade 17, OpenSCAD 17, a formula 5 |
|  |  | full turn | compared | [patterns_circle](../kernel/cases/judged/patterns_circle.txt): OpenCascade 10, OpenSCAD 10, a formula 6 |
|  |  | part of a turn, one side | compared | [patterns_circle](../kernel/cases/judged/patterns_circle.txt): OpenCascade 5, OpenSCAD 5, a formula 4 |
|  |  | part of a turn, symmetric | compared | [patterns_circle](../kernel/cases/judged/patterns_circle.txt): OpenCascade 5, OpenSCAD 5, a formula 4 |
|  |  | on a staircase | compared | [patterns_circle](../kernel/cases/judged/patterns_circle.txt): OpenCascade 8, OpenSCAD 8, a formula 5 |
| Pattern along a path | often wanted | along a curve or a chain of edges, turning with it or not | compared | [patterns_features](../kernel/cases/judged/patterns_features.txt), [patterns_path](../kernel/cases/judged/patterns_path.txt): OpenCascade 43, OpenSCAD 43, a formula 39 |
| Mirror | everyday modelling | bodies at a plane | compared | [by hand](../kernel/feature/tests/steps/moves.rs), [patterns_mirror](../kernel/cases/judged/patterns_mirror.txt): OpenCascade 10, OpenSCAD 10, a formula 10 |
|  |  | features and faces | compared | [patterns_faces](../kernel/cases/judged/patterns_faces.txt), [patterns_features](../kernel/cases/judged/patterns_features.txt): OpenCascade 11, OpenSCAD 11, a formula 10 |
|  |  | joined to the original in one step | compared | [patterns_mirror](../kernel/cases/judged/patterns_mirror.txt): OpenCascade 19, OpenSCAD 18, a formula 17 |
|  |  | bodies | compared | [patterns_mirror](../kernel/cases/judged/patterns_mirror.txt): OpenCascade 10, OpenSCAD 10, a formula 10 |
| Move and turn | everyday modelling | by a matrix, around an axis | compared elsewhere |  |
|  |  | copy | compared elsewhere |  |
|  |  | from point to point, two points on two points, align faces | compared | [helpers_places](../kernel/cases/judged/helpers_places.txt): OpenCascade 17, OpenSCAD 17, a formula 17 |
|  |  | surface bodies: move, turn, mirror, scale, repeat | compared | [sheets_move](../kernel/cases/judged/sheets_move.txt): OpenCascade 23, OpenSCAD 22, a formula 24 |
| Scale | everyday modelling | evenly, smaller, or up to 1.25 times as large | compared elsewhere |  |
|  |  | evenly, curved bodies more than 1.25 times as large | compared | [deform_even](../kernel/cases/judged/deform_even.txt), [openscad_stretched](../kernel/cases/judged/openscad_stretched.txt): OpenCascade 13, OpenSCAD 12, a formula 13 |
|  |  | unevenly: cylinders become elliptical, faces become splines | compared | [deform_affine](../kernel/cases/judged/deform_affine.txt), [openscad_stretched](../kernel/cases/judged/openscad_stretched.txt): OpenCascade 34, OpenSCAD 32, a formula 33 |
| Lay parts out on a plate | special fields | outlines or boxes packed on a plane or in a box, with a gap | compared | [measure_arrange](../kernel/cases/judged/measure_arrange.txt), [measure_boxes](../kernel/cases/judged/measure_boxes.txt): OpenCascade 25, OpenSCAD 21, a formula 19 |
| Helping planes, axes and points | everyday modelling | plane beside a plane or face | compared elsewhere |  |
|  |  | plane turned around a line | compared elsewhere |  |
|  |  | plane through three points | compared elsewhere |  |
|  |  | plane by a point and a direction | compared | [validate-rest-construction](../kernel/cases/judged/validate-rest-construction.txt): OpenCascade 6, OpenSCAD 6, a formula 4 |
|  |  | axis by a line | compared | [validate-rest-construction](../kernel/cases/judged/validate-rest-construction.txt): OpenCascade 7, OpenSCAD 7, a formula 7 |
|  |  | plane in the middle between two faces, through two edges | compared | [helpers_planes](../kernel/cases/judged/helpers_planes.txt): OpenCascade 20, a formula 20 |
|  |  | plane touching a round face, at an angle or at a point | compared | [helpers_planes](../kernel/cases/judged/helpers_planes.txt): OpenCascade 16, a formula 16 |
|  |  | plane across a path at a distance | compared elsewhere |  |
|  |  | axis where two planes meet, axis square to a face at a point | compared | [validate-rest-construction](../kernel/cases/judged/validate-rest-construction.txt): OpenCascade 8, OpenSCAD 8, a formula 6 |
|  |  | axis of a cylinder, cone or ring | compared | [helpers_axes](../kernel/cases/judged/helpers_axes.txt): OpenCascade 7, a formula 7 |
|  |  | point at a corner, where two edges, three planes, or an edge and a plane meet; centre of a circle, ball or ring | compared | [helpers_points](../kernel/cases/judged/helpers_points.txt): OpenCascade 28, a formula 28 |
| Copies on given places | often wanted | on given points | compared | [patterns_places](../kernel/cases/judged/patterns_places.txt): OpenCascade 10, OpenSCAD 10, a formula 8 |
|  |  | turned into given frames | compared | [patterns_places](../kernel/cases/judged/patterns_places.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | square grid inside an outline | compared | [patterns_places](../kernel/cases/judged/patterns_places.txt): OpenCascade 10, OpenSCAD 10, a formula 10 |
|  |  | hexagonal grid inside an outline | compared | [patterns_places](../kernel/cases/judged/patterns_places.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | at random inside an outline | compared | [patterns_places](../kernel/cases/judged/patterns_places.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |
|  |  | pattern of a pattern | compared | [patterns_places](../kernel/cases/judged/patterns_places.txt): OpenCascade 9, OpenSCAD 9, a formula 9 |
|  |  | size changes from copy to copy | compared | [patterns_features](../kernel/cases/judged/patterns_features.txt), [patterns_places](../kernel/cases/judged/patterns_places.txt): OpenCascade 8, OpenSCAD 8, a formula 8 |
|  |  | angle changes from copy to copy | compared | [patterns_features](../kernel/cases/judged/patterns_features.txt), [patterns_places](../kernel/cases/judged/patterns_places.txt): OpenCascade 6, OpenSCAD 6, a formula 6 |

## Curves and surfaces themselves

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Plane and middle line of given things | special fields | plane that lies best between many points; the plane in which some edges lie | compared | [helpers_best](../kernel/cases/judged/helpers_best.txt): OpenCascade 17, a formula 17 |
|  |  | middle line of a body that looks like a pipe | compared | [helpers_pipe](../kernel/cases/judged/helpers_pipe.txt): OpenCascade 14, a formula 14 |
| Work on NURBS curves and surfaces | everyday modelling | points, derivatives, cut, reversed, with more knots, with a higher degree | compared | [OpenCascade](../kernel/geom/tests/occ.rs), [curves_bend](../kernel/cases/judged/curves_bend.txt), [curves_cut](../kernel/cases/judged/curves_cut.txt), [curves_knots](../kernel/cases/judged/curves_knots.txt): OpenCascade 64, OpenSCAD 64, a formula 27 |
|  |  | circles, ellipses, extruded and revolved surfaces as NURBS | compared | [validate-rest-nurbs](../kernel/cases/judged/validate-rest-nurbs.txt): OpenCascade 22, OpenSCAD 8, a formula 21 |
|  |  | take knots out, lower the degree, within a tolerance | compared | [curves_knots](../kernel/cases/judged/curves_knots.txt): OpenCascade 24, OpenSCAD 24, a formula 8 |
|  |  | several curves into one | compared | [curves_joined](../kernel/cases/judged/curves_joined.txt): OpenCascade 15, OpenSCAD 16, a formula 6 |
|  |  | into Bezier pieces and back | compared | [curves_bezier](../kernel/cases/judged/curves_bezier.txt): OpenCascade 27, OpenSCAD 27, a formula 11 |
|  |  | periodic curves and surfaces as such | compared | [curves-2_periodic](../kernel/cases/judged/curves-2_periodic.txt), [curves-2_periodic_surface](../kernel/cases/judged/curves-2_periodic_surface.txt): OpenCascade 36, OpenSCAD 34, a formula 34 |
| Simpler curve near a curve | often wanted | curve near many points, within a tolerance | compared | [curves_fit](../kernel/cases/judged/curves_fit.txt): OpenCascade 31, OpenSCAD 28, a formula 21 |
|  |  | curve or surface with fewer points, within a tolerance | compared | [curves_simpler](../kernel/cases/judged/curves_simpler.txt): OpenCascade 18, OpenSCAD 12, a formula 17 |
|  |  | smoothest curve with given ends | compared | [curves-2_fair](../kernel/cases/judged/curves-2_fair.txt): OpenCascade 37, OpenSCAD 22, a formula 27 |
| Recognise simple shapes | often wanted | two descriptions of one surface | own test | [by hand](../kernel/geom/tests/same.rs) |
|  |  | a NURBS curve that is a line, circle or ellipse | compared | [convert_curves](../kernel/cases/judged/convert_curves.txt): OpenCascade 14, a formula 14 |
|  |  | a NURBS surface that is a plane, cylinder, cone, ball or ring | compared | [convert_surfaces](../kernel/cases/judged/convert_surfaces.txt): OpenCascade 15, a formula 15 |
| Nearest points | everyday modelling | point and curve, point and surface | compared | [OpenCascade](../kernel/geom/tests/occ.rs), [sections_nearest](../kernel/cases/judged/sections_nearest.txt): OpenCascade 14, a formula 4 |
|  |  | two curves, curve and surface, two surfaces: all places, exactly | compared | [curves_near](../kernel/cases/judged/curves_near.txt), [curves_near_surface](../kernel/cases/judged/curves_near_surface.txt): OpenCascade 30, OpenSCAD 41, a formula 35 |
| Where curves and surfaces cross | everyday modelling | two curves | compared | [curves_meet](../kernel/cases/judged/curves_meet.txt): OpenCascade 1, a formula 1 |
|  |  | curve and surface | compared | [curves_meet](../kernel/cases/judged/curves_meet.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | two surfaces, also where they only touch | compared | [sections_curve](../kernel/cases/judged/sections_curve.txt): OpenCascade 18, a formula 7 |
| Bend, length and direction of curves and surfaces | everyday modelling | point, direction, normal, length | compared | [OpenCascade](../kernel/geom/tests/occ.rs), [curves_bend](../kernel/cases/judged/curves_bend.txt), [curves_place](../kernel/cases/judged/curves_place.txt): OpenCascade 38, OpenSCAD 38, a formula 25 |
|  |  | bend of a curve and of a surface (curvature, both main directions) | compared | [curves_bend](../kernel/cases/judged/curves_bend.txt), [curves_bend_surface](../kernel/cases/judged/curves_bend_surface.txt): OpenCascade 39, OpenSCAD 39, a formula 27 |
|  |  | place at a length along a curve, evenly spaced places | compared | [curves_place](../kernel/cases/judged/curves_place.txt): OpenCascade 18, OpenSCAD 18, a formula 13 |
|  |  | where a curve bends most and least, and its turning points | compared | [curves_special](../kernel/cases/judged/curves_special.txt): OpenCascade 17, OpenSCAD 17, a formula 10 |
| Lines and circles that touch others | special fields | lines touching two curves | compared | [sketch-edit-touch](../kernel/cases/judged/sketch-edit-touch.txt): OpenCascade 16, a formula 6 |
|  |  | circles touching two or three curves, with a radius or a centre on a curve; all answers | compared | [sketch-edit-touch](../kernel/cases/judged/sketch-edit-touch.txt): OpenCascade 31, a formula 26 |
|  |  | curves on which the centres of all touching circles lie | compared | [sketch-edit-touch](../kernel/cases/judged/sketch-edit-touch.txt): OpenCascade 15, a formula 7 |
| Where curves and surfaces meet | everyday modelling | all points where two curves, or a curve and a surface meet | compared | [curves_meet](../kernel/cases/judged/curves_meet.txt), [validate-rest-nurbs](../kernel/cases/judged/validate-rest-nurbs.txt): OpenCascade 24, OpenSCAD 20, a formula 20 |
| Curve beside a curve | often wanted | beside a curve, in a plane and in space | compared | [curves_offset](../kernel/cases/judged/curves_offset.txt): OpenCascade 17, OpenSCAD 17, a formula 11 |
| Curve made longer | often wanted | straight, round, as it bends, up to a point | compared | [curves_extend](../kernel/cases/judged/curves_extend.txt), [curves_extend_to](../kernel/cases/judged/curves_extend_to.txt): OpenCascade 39, OpenSCAD 39, a formula 17 |
| Curve cut, turned around, begun elsewhere | often wanted | at places along it, a range, turned around, begun elsewhere | compared | [curves_cut](../kernel/cases/judged/curves_cut.txt): OpenCascade 20, OpenSCAD 20, a formula 7 |
| Spline surface cut, refined, extended, shifted | often wanted | cut to a range, split | compared | [surfaces_tools](../kernel/cases/judged/surfaces_tools.txt): OpenCascade 5, OpenSCAD 4, a formula 5 |
|  |  | raise the degree | compared | [surfaces_tools](../kernel/cases/judged/surfaces_tools.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | insert knots | compared | [surfaces_tools](../kernel/cases/judged/surfaces_tools.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | swap or reverse the directions | compared | [surfaces_tools](../kernel/cases/judged/surfaces_tools.txt): OpenCascade 2, OpenSCAD 2, a formula 2 |
|  |  | extend | compared | [surfaces_extend](../kernel/cases/judged/surfaces_extend.txt): OpenCascade 13, a formula 13 |
|  |  | offset, exact | compared | [surfaces_offset](../kernel/cases/judged/surfaces_offset.txt): OpenCascade 7, a formula 7 |
|  |  | offset, fitted within a distance | compared | [surfaces_offset](../kernel/cases/judged/surfaces_offset.txt): OpenCascade 5, a formula 5 |
| Surface as a spline and as Bezier patches | often wanted | Bezier patches and back | compared | [surfaces_tools](../kernel/cases/judged/surfaces_tools.txt): OpenCascade 1, OpenSCAD 1, a formula 1 |
|  |  | cylinder, cone, ball and ring as a spline | compared | [surfaces_tools](../kernel/cases/judged/surfaces_tools.txt): OpenCascade 4, a formula 4 |
| Bends of a surface | often wanted | curvature at a point | compared | [surfaces_curvature](../kernel/cases/judged/surfaces_curvature.txt): OpenCascade 12, a formula 12 |

## Measuring

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Volume, area, centre, inertia | everyday modelling | volume, area, centre of flat and round bodies | compared elsewhere |  |
|  |  | the same with spline faces | compared | [by hand](../kernel/body/tests/measure/measure_spline.rs), [convert_whole](../kernel/cases/judged/convert_whole.txt), [loft_guides](../kernel/cases/judged/loft_guides.txt): OpenCascade 2, OpenSCAD 3, a formula 3 |
|  |  | moments and main axes of inertia | compared | [validate-rest-mass](../kernel/cases/judged/validate-rest-mass.txt): OpenCascade 17, OpenSCAD 17, a formula 17 |
|  |  | a warranted error for each number | compared | [measure_mass](../kernel/cases/judged/measure_mass.txt): OpenCascade 15, OpenSCAD 10, a formula 12 |
| Box around a body | everyday modelling | along the axes, exact | compared elsewhere |  |
|  |  | along any given axes | compared | [by hand](../kernel/body/tests/measure/measure_around.rs), [measure_smallest](../kernel/cases/judged/measure_smallest.txt): OpenCascade 1, a formula 1 |
|  |  | the smallest box in any direction | compared | [measure_smallest](../kernel/cases/judged/measure_smallest.txt): OpenCascade 32, a formula 27 |
| Smallest distance | everyday modelling | between bodies, faces, edges, points | compared | [distance](../kernel/cases/judged/distance.txt), [measure_apart](../kernel/cases/judged/measure_apart.txt): OpenCascade 19, a formula 19 |
|  |  | angle between faces and edges | compared | [by hand](../kernel/body/tests/measure/measure_values.rs), [measure_apart](../kernel/cases/judged/measure_apart.txt): OpenCascade 6, a formula 6 |
|  |  | the largest distance between two things | compared | [measure_far](../kernel/cases/judged/measure_far.txt): OpenCascade 14, a formula 11 |
| Is a point inside | everyday modelling | in a body | compared elsewhere |  |
|  |  | on a face | compared | [validate-rest-inside](../kernel/cases/judged/validate-rest-inside.txt): OpenCascade 5, a formula 2 |
| Shoot a ray at a body | often wanted | all faces that a ray meets, in order, exactly | compared | [analysis_ray](../kernel/cases/judged/analysis_ray.txt): OpenCascade 17, OpenSCAD 5, a formula 13 |
| Do bodies overlap | everyday modelling | common room of two solids, with its volume | compared | [by hand](../kernel/body/tests/measure/measure_overlap.rs), [measure_clash](../kernel/cases/judged/measure_clash.txt): OpenCascade 4, OpenSCAD 4, a formula 3 |
|  |  | clashes of a whole assembly | compared | [measure_clash](../kernel/cases/judged/measure_clash.txt): OpenCascade 17, OpenSCAD 11, a formula 14 |
| Quality of a surface | special fields | draft angle, bend and smoothness of borders over a whole body | compared | [analysis_bend](../kernel/cases/judged/analysis_bend.txt), [analysis_gap](../kernel/cases/judged/analysis_gap.txt), [analysis_hull](../kernel/cases/judged/analysis_hull.txt), [analysis_seam](../kernel/cases/judged/analysis_seam.txt), [analysis_slant](../kernel/cases/judged/analysis_slant.txt): OpenCascade 34, OpenSCAD 12, a formula 22 |
|  |  | thinnest wall | compared | [analysis_wall](../kernel/cases/judged/analysis_wall.txt): OpenCascade 13, a formula 12 |
| Slopes and undercuts of faces | often wanted | slope of every face for a direction | compared | [draft_angle](../kernel/cases/judged/draft_angle.txt): OpenCascade 16, a formula 16 |
|  |  | undercuts for a direction | compared | [draft_undercut](../kernel/cases/judged/draft_undercut.txt): OpenCascade 16, a formula 16 |

## Views and drawings

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| View with hidden lines | everyday modelling | visible and hidden edges of a body from any direction, as exact curves | compared | [drawings_lines](../kernel/cases/judged/drawings_lines.txt): OpenCascade 31, a formula 17 |
|  |  | outlines of round faces (silhouettes) | compared | [drawings_inside](../kernel/cases/judged/drawings_inside.txt): OpenSCAD 12, a formula 8 |
|  |  | quick version on triangles | compared | [drawings_quick](../kernel/cases/judged/drawings_quick.txt): OpenCascade 17, a formula 5 |
|  |  | sections with hatching: whole, half, stepped, turned, broken out | compared | [drawings_section](../kernel/cases/judged/drawings_section.txt): OpenCascade 20, OpenSCAD 18, a formula 6 |
| Outline seen from a direction | often wanted | the curves on round and free faces where the look only touches them | compared | [sections_silhouette](../kernel/cases/judged/sections_silhouette.txt): OpenCascade 18, a formula 12 |
|  |  | the shadow of a body as a flat area | compared | [openscad_projection](../kernel/cases/judged/openscad_projection.txt), [sections_shadow](../kernel/cases/judged/sections_shadow.txt): OpenCascade 25, OpenSCAD 22, a formula 22 |
| Section through a body | everyday modelling | flat areas with holes where a plane cuts bodies, exact curves | compared | [openscad_projection](../kernel/cases/judged/openscad_projection.txt), [sections_view](../kernel/cases/judged/sections_view.txt): OpenCascade 26, OpenSCAD 22, a formula 18 |
| Throw a curve onto a body | often wanted | along a direction or from a point, onto all faces that are met | compared | [sections_along](../kernel/cases/judged/sections_along.txt): OpenCascade 23, a formula 9 |
|  |  | square to the faces | compared | [sections_square](../kernel/cases/judged/sections_square.txt): OpenCascade 14, a formula 4 |

## Triangle meshes

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Triangles for a body | everyday modelling | within 0.002 mm, closed | compared elsewhere |  |
|  |  | with a chosen distance, angle or longest side, coarser and finer | compared | [tessellation_fits](../kernel/cases/judged/tessellation_fits.txt), [tessellation_limits](../kernel/cases/judged/tessellation_limits.txt), [tessellation_steps](../kernel/cases/judged/tessellation_steps.txt), [tessellation_surface](../kernel/cases/judged/tessellation_surface.txt): OpenCascade 36, OpenSCAD 25, a formula 32 |
| Join, cut, intersect meshes | everyday modelling | flat facets | compared | [OpenSCAD](../kernel/cases), [mesh-bodies-boolean](../kernel/cases/judged/mesh-bodies-boolean.txt): OpenCascade 24, OpenSCAD 24, a formula 13 |
|  |  | meshes from files that are not clean | compared | [mesh-bodies-boolean](../kernel/cases/judged/mesh-bodies-boolean.txt): OpenCascade 24, OpenSCAD 24, a formula 13 |
| Cut a mesh with a plane | often wanted | into two closed meshes | compared | [OpenSCAD](../kernel/cases) |
|  |  | as outlines | compared | [mesh-shapes-cut](../kernel/cases/judged/mesh-shapes-cut.txt): OpenCascade 22, OpenSCAD 17, a formula 20 |
| Make a body of a mesh | often wanted | one flat face for each triangle, neighbours in one plane merged | compared | [mesh-bodies-flat](../kernel/cases/judged/mesh-bodies-flat.txt): OpenCascade 13, OpenSCAD 12, a formula 12 |
|  |  | planes, cylinders, cones, balls recognised | compared | [mesh-bodies-to-body](../kernel/cases/judged/mesh-bodies-to-body.txt): OpenCascade 17, OpenSCAD 18, a formula 18 |
|  |  | free surfaces laid over it | compared | [mesh-bodies-free](../kernel/cases/judged/mesh-bodies-free.txt): OpenCascade 11, OpenSCAD 10, a formula 9 |
| Repair a mesh | often wanted | close holes, join points, turn triangles, remove doubles and self-crossings | compared | [mesh-bodies-repair](../kernel/cases/judged/mesh-bodies-repair.txt): OpenCascade 16, OpenSCAD 16, a formula 15 |
| Fewer or better triangles | special fields | fewer triangles within a tolerance | compared | [mesh-shapes-net](../kernel/cases/judged/mesh-shapes-net.txt): OpenCascade 25, OpenSCAD 15, a formula 25 |
|  |  | even triangles | compared | [mesh-shapes-net](../kernel/cases/judged/mesh-shapes-net.txt): OpenCascade 14, OpenSCAD 14, a formula 14 |
|  |  | smoother surface | compared | [mesh-shapes-net](../kernel/cases/judged/mesh-shapes-net.txt): OpenCascade 14, OpenSCAD 14, a formula 14 |
| Parts and face groups of a mesh | special fields | separate pieces, groups of faces by angle, remove some | compared | [mesh-parts-groups](../kernel/cases/judged/mesh-parts-groups.txt), [mesh-parts-pieces](../kernel/cases/judged/mesh-parts-pieces.txt): OpenCascade 24, OpenSCAD 19, a formula 24 |
| Hollow a mesh | special fields | wall of a given thickness inside or outside a mesh | compared | [mesh-shapes-wall](../kernel/cases/judged/mesh-shapes-wall.txt): OpenCascade 22, OpenSCAD 22, a formula 20 |
| Lattices and volume bodies | special fields | gyroid and strut lattices, by a function in space, as a mesh | compared | [lattice_bars](../kernel/cases/judged/lattice_bars.txt), [lattice_fill](../kernel/cases/judged/lattice_fill.txt), [lattice_mesh](../kernel/cases/judged/lattice_mesh.txt): OpenCascade 45, OpenSCAD 34, a formula 25 |

## Files

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| STEP | everyday modelling | read bodies with exact faces, names, colours, parts | compared elsewhere |  |
|  |  | write the same | compared | [step-faults_more](../kernel/cases/judged/step-faults_more.txt): OpenCascade 3, OpenSCAD 1, a formula 3 |
|  |  | read curves on surfaces, single curves and points | compared | [step_curves](../kernel/cases/judged/step_curves.txt), [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 30, a formula 20 |
|  |  | dimensions and tolerances (AP242) | compared | [step_pmi](../kernel/cases/judged/step_pmi.txt): OpenCascade 35, a formula 35 |
|  |  | damaged files and faces that share no edges | compared | [step_open](../kernel/cases/judged/step_open.txt), [step_shapes](../kernel/cases/judged/step_shapes.txt): OpenCascade 5, OpenSCAD 3, a formula 6 |
|  |  | every kind of surface and curve | compared | [step-faults](../kernel/cases/judged/step-faults.txt), [step-faults_more](../kernel/cases/judged/step-faults_more.txt), [step-faults_tubes](../kernel/cases/judged/step-faults_tubes.txt), [step_open](../kernel/cases/judged/step_open.txt), [step_shapes](../kernel/cases/judged/step_shapes.txt): OpenCascade 61, OpenSCAD 36, a formula 53 |
|  |  | units | compared | [step_shapes](../kernel/cases/judged/step_shapes.txt): OpenCascade 10, OpenSCAD 4, a formula 10 |
|  |  | assemblies, mirrored places and copies | compared | [step_shapes](../kernel/cases/judged/step_shapes.txt): OpenCascade 7, OpenSCAD 3, a formula 8 |
|  |  | faces around the tips of a surface | compared | [step-faults_turned](../kernel/cases/judged/step-faults_turned.txt), [step_tips](../kernel/cases/judged/step_tips.txt): OpenCascade 24, OpenSCAD 22, a formula 24 |
|  |  | read layers | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 2, a formula 2 |
|  |  | read materials | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 4, a formula 4 |
|  |  | read checking values | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 3, a formula 3 |
|  |  | read hidden things | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 2, a formula 2 |
|  |  | read documents | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 1, a formula 1 |
|  |  | write layers | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 2, a formula 2 |
|  |  | write materials | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 1, a formula 1 |
|  |  | write checking values | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 2, a formula 2 |
|  |  | write single curves and points | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 2, a formula 2 |
|  |  | write hidden things | compared | [step_extra](../kernel/cases/judged/step_extra.txt): OpenCascade 1, a formula 1 |
| STL | everyday modelling | write, binary | compared elsewhere |  |
|  |  | write as text, with chosen fineness | compared | [mesh-files](../kernel/cases/judged/mesh-files.txt): OpenCascade 4, OpenSCAD 4, a formula 3 |
|  |  | read, binary and text | compared | [mesh-files](../kernel/cases/judged/mesh-files.txt): OpenCascade 15, OpenSCAD 15, a formula 12 |
| 3MF | everyday modelling | write with names and colours | compared | [validate-rest-threemf](../kernel/cases/judged/validate-rest-threemf.txt): OpenCascade 4, OpenSCAD 2, a formula 4 |
|  |  | read | compared | [mesh-files](../kernel/cases/judged/mesh-files.txt): OpenCascade 10, OpenSCAD 10, a formula 8 |
| GLB | often wanted | write | own test | [by hand](../kernel/io/tests/write/glb.rs) |
|  |  | read | compared | [mesh-files](../kernel/cases/judged/mesh-files.txt): OpenCascade 11, OpenSCAD 11, a formula 8 |
| DXF | often wanted | write closed outlines with exact arcs | compared | [by hand](../kernel/io/tests/write/dxf.rs), [dxf_write](../kernel/cases/judged/dxf_write.txt): OpenCascade 3, OpenSCAD 3, a formula 3 |
|  |  | write splines, layers, dimensions | compared | [dxf_write](../kernel/cases/judged/dxf_write.txt): OpenCascade 22, OpenSCAD 13, a formula 22 |
|  |  | read | compared | [dxf_lookup](../kernel/cases/judged/dxf_lookup.txt), [dxf_read](../kernel/cases/judged/dxf_read.txt): OpenCascade 48, OpenSCAD 34, a formula 47 |
| Other formats | often wanted | IGES in and out | compared | [iges_entities](../kernel/cases/judged/iges_entities.txt), [iges_read](../kernel/cases/judged/iges_read.txt), [iges_write](../kernel/cases/judged/iges_write.txt): OpenCascade 72, OpenSCAD 49, a formula 59 |
|  |  | OBJ, PLY, OFF in and out | compared | [mesh-files](../kernel/cases/judged/mesh-files.txt): OpenCascade 30, OpenSCAD 30, a formula 24 |
|  |  | SVG and PDF out | own test | [by hand](../kernel/drawing/tests/files/pdf.rs), [by hand](../kernel/drawing/tests/files/svg.rs) |
|  |  | OpenCascade's own BREP text in and out | compared | [iges_brep_kinds](../kernel/cases/judged/iges_brep_kinds.txt), [iges_brep_read](../kernel/cases/judged/iges_brep_read.txt), [iges_brep_write](../kernel/cases/judged/iges_brep_write.txt): OpenCascade 36, OpenSCAD 24, a formula 28 |
|  |  | SAT out | missing | the published description of the format has to be read first |
|  |  | Fusion's own archive (F3D) | missing | closed format; only Fusion reads it |
|  |  | USD out | compared | [files-2_usd](../kernel/cases/judged/files-2_usd.txt): OpenCascade 18, OpenSCAD 12, a formula 18 |

## Sheet metal

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Flanges | special fields | flat sheet from an outline | compared | [sheet-metal-flange](../kernel/cases/judged/sheet-metal-flange.txt): OpenCascade 4, OpenSCAD 4, a formula 4 |
|  |  | along an open line with bends (contour flange) | compared | [sheet-metal-contour](../kernel/cases/judged/sheet-metal-contour.txt): OpenCascade 15, OpenSCAD 15, a formula 15 |
|  |  | at an edge, with angle, height, relief and corner | compared | [sheet-metal-flange](../kernel/cases/judged/sheet-metal-flange.txt): OpenCascade 22, OpenSCAD 22, a formula 9 |
| Sheet between two outlines | special fields | bent or folded in facets | compared | [sheet-metal-loft](../kernel/cases/judged/sheet-metal-loft.txt), [sheet-metal-loft-flat](../kernel/cases/judged/sheet-metal-loft-flat.txt): OpenCascade 34, OpenSCAD 34, a formula 18 |
| Hem | special fields | flat, open, rolled, teardrop, rope, double | compared | [sheet-metal-hem](../kernel/cases/judged/sheet-metal-hem.txt): OpenCascade 17, OpenSCAD 17, a formula 14 |
| Fold and unfold | special fields | bend along a line | compared | [sheet-metal-fold](../kernel/cases/judged/sheet-metal-fold.txt): OpenCascade 20, OpenSCAD 20, a formula 20 |
|  |  | unfold with K factor, fold back | compared | [sheet-metal-unfold](../kernel/cases/judged/sheet-metal-unfold.txt): OpenCascade 13, OpenSCAD 13, a formula 13 |
|  |  | flat pattern with bend lines | compared | [sheet-metal-unfold](../kernel/cases/judged/sheet-metal-unfold.txt): OpenCascade 6, OpenSCAD 3, a formula 3 |
|  |  | join two sheets by a bend; marks for a press brake | compared | [sheet-metal-join](../kernel/cases/judged/sheet-metal-join.txt): OpenCascade 18, OpenSCAD 18, a formula 18 |
|  |  | solid of even thickness to sheet metal | compared | [sheet-metal-solid](../kernel/cases/judged/sheet-metal-solid.txt): OpenCascade 14, OpenSCAD 14, a formula 14 |
| Corners and rips | special fields | close or overlap a corner | compared | [sheet-metal-corner](../kernel/cases/judged/sheet-metal-corner.txt): OpenCascade 10, OpenSCAD 10, a formula 10 |
|  |  | rip along an edge, a face or between two points | compared | [sheet-metal-rip](../kernel/cases/judged/sheet-metal-rip.txt): OpenCascade 22, OpenSCAD 22, a formula 13 |
|  |  | round and bevel corners of the sheet | compared | [sheet-metal-corner](../kernel/cases/judged/sheet-metal-corner.txt): OpenCascade 8, OpenSCAD 8, a formula 8 |
| Punches and pressed forms | special fields | louvre, bead, dome, bridge, dimple, collar | compared | [sheet-metal-form](../kernel/cases/judged/sheet-metal-form.txt): OpenCascade 19, OpenSCAD 19, a formula 19 |
|  |  | punches, one by one and in rows | compared | [sheet-metal-punch](../kernel/cases/judged/sheet-metal-punch.txt): OpenCascade 16, OpenSCAD 16, a formula 14 |

## Free forms by hand

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Sculpted bodies | special fields | control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror | compared | [forms](../kernel/cases/judged/forms.txt), [forms_bevel](../kernel/cases/judged/forms_bevel.txt), [forms_bridge](../kernel/cases/judged/forms_bridge.txt), [forms_crease](../kernel/cases/judged/forms_crease.txt), [forms_divide](../kernel/cases/judged/forms_divide.txt), [forms_extend](../kernel/cases/judged/forms_extend.txt), [forms_fit](../kernel/cases/judged/forms_fit.txt), [forms_pipe](../kernel/cases/judged/forms_pipe.txt), [forms_pull](../kernel/cases/judged/forms_pull.txt), [forms_sections](../kernel/cases/judged/forms_sections.txt), [forms_start](../kernel/cases/judged/forms_start.txt), [forms_straighten](../kernel/cases/judged/forms_straighten.txt), [forms_symmetry](../kernel/cases/judged/forms_symmetry.txt), [forms_thick](../kernel/cases/judged/forms_thick.txt), [forms_tspline](../kernel/cases/judged/forms_tspline.txt), [forms_weld](../kernel/cases/judged/forms_weld.txt): OpenCascade 336, OpenSCAD 253, a formula 28 |
|  |  | as an exact body of spline faces | compared | [forms](../kernel/cases/judged/forms.txt), [forms_from_body](../kernel/cases/judged/forms_from_body.txt): OpenCascade 29, OpenSCAD 24, a formula 3 |

## Other steps of a document

| Operation | Needed | Variant | State | Shown by |
| --- | --- | --- | --- | --- |
| Bodies put in from outside | often wanted | a body made by a program, put into the design | compared elsewhere |  |
|  |  | a step of one's own with its own settings | compared | [history_own](../kernel/cases/judged/history_own.txt): OpenCascade 11, OpenSCAD 11, a formula 11 |
|  |  | parts of another design, linked | compared | [history_linked](../kernel/cases/judged/history_linked.txt): OpenCascade 11, OpenSCAD 11, a formula 11 |
| Take a body out of the design | everyday modelling | body or component | compared elsewhere |  |
