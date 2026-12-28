# Validation report

What of the kernel, version 0.1.0, is validated, what is proved, and what is left. Written by a program from [the list of operations](operations.md), [the noted proofs](../kernel/proved.json), [the claims](../kernel/claims.toml) and the tests. [How to keep it right](../.agent/specs/04_validation_report.md).

[In short](#in-short) · [what the words mean](#what-the-words-mean) · [proofs](#proofs) · [validated operations](#validated-operations) · [what is left](#what-is-left) · [check it yourself](#check-it-yourself)

## In short

|  | Now | Left |
| --- | ---: | --- |
| Operations with every variant written and validated | **76** of 155 | 79 |
| Operations with at least one validated variant | **119** of 155 | 32 not begun |
| Variants written | **491** of 630 | 139 |
| Variants validated, of those written | **472** of 491 | 19 |
| Crates proved to have no undefined behaviour | **8** of 8 | 0 |
| Operations proved to make the right shape | **0** | all: this is compared, not proved |

Variants differ much in size, so these numbers count lines of the list, not work.

## What the words mean

| Word | It means | It does not mean |
| --- | --- | --- |
| **Compared** | a test holds the result against OpenCascade or OpenSCAD, for the cases it lists | that other sizes are right too |
| **Own test** | a test holds it against numbers worked out by hand or by a formula | that another program agrees |
| **Elsewhere** | it was compared with Fusion 360 for parts that are not public | that you can repeat it here |
| **Validated** | one of these three | proved |
| **Proved** | Rattle has shown it for every input, and only what the table of proofs says | that a shape is right, that nothing panics, or that it ends |

More on comparing, and its limits: [checking](checking.md).

## Proofs

| Crate | Lines | No undefined behaviour | Contracts that hold | Proved on | Took | Memory |
| --- | ---: | --- | --- | --- | ---: | ---: |
| `num` | 3,036 | **proved** | `add` | 2026-12-26 | 9 s | 1.3 GB |
| `geom` | 19,393 | **proved** |  | 2026-12-26 | 93 s | 4.9 GB |
| `area2d` | 4,153 | **proved** |  | 2026-12-26 | 30 s | 2.0 GB |
| `body` | 25,225 | **proved** |  | 2026-12-26 | 5 min | 6.0 GB |
| `sketch` | 18,017 | **proved** |  | 2026-12-26 | 95 s | 4.8 GB |
| `feature` | 52,481 | **proved** |  | 2026-12-26 | 21 min | 10.3 GB |
| `io` | 18,075 | **proved** |  | 2026-12-26 | 90 s | 4.9 GB |
| `echoes_kernel` | 162 | **proved** |  | 2026-12-26 | 21 s | 1.6 GB |

A proof rests on Rattle's compiler and logic, on the contracts of Rattle's library, which are not checked here, and on the crates below. Times are those of a laptop with six threads, and the memory counts what lay in its swap file. It speaks about exactly the code it was made for: when that changes, this table says "out of date".

## Validated operations

How many variants of each operation are validated, and by what. Which ones, and by which test: [the list](operations.md).

### Sketch: curves

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Point | 1 of 1 |  |  | 1 | nothing |
| Line | 2 of 3 | 1 |  | 1 | 1 to validate |
| Rectangle | 3 of 3 | 2 |  | 1 | nothing |
| Regular polygon | 2 of 2 | 2 |  |  | nothing |
| Slot | 2 of 2 | 2 |  |  | nothing |
| Circle | 5 of 5 | 4 |  | 1 | nothing |
| Arc | 4 of 5 | 2 |  | 2 | 1 to validate |
| Ellipse | 2 of 2 | 1 | 1 |  | nothing |
| Conic arc (parabola, hyperbola, by rho) | 3 of 3 | 3 |  |  | nothing |
| Spline through points | 5 of 6 | 2 | 1 | 2 | 1 to write |
| Helix and spiral | 3 of 3 | 3 |  |  | nothing |
| Curves on a face | 1 of 2 |  | 1 |  | 1 to write |
| Letters | 16 of 16 | 13 |  | 3 | nothing |

### Sketch: changing curves

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Round a corner of a sketch | 3 of 3 | 2 |  | 1 | nothing |
| Bevel a corner of a sketch | 1 of 1 | 1 |  |  | nothing |
| Trim, extend and break curves | 4 of 4 | 4 |  |  | nothing |
| Curves at a distance | 9 of 10 | 8 |  | 1 | 1 to validate |
| Move, copy, turn and scale curves | 4 of 4 | 3 | 1 |  | nothing |
| Mirror and patterns in a sketch | 3 of 3 | 3 |  |  | nothing |
| Edges and faces as sketch curves | 1 of 5 |  |  | 1 | 4 to write |
| Curves of a sketch thrown onto a face | 3 of 3 | 3 |  |  | nothing |

### Sketch: rules and dimensions

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Rules between curves | 33 of 34 | 18 | 8 | 7 | 1 to write |
| Dimensions in a sketch | 13 of 14 | 6 | 5 | 2 | 1 to write |
| Solving | 2 of 2 |  | 1 | 1 | nothing |

### Flat areas

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Areas between curves (profiles) | 8 of 8 | 1 | 1 | 6 | nothing |
| Join, cut and intersect flat areas | 1 of 1 |  | 1 |  | nothing |
| Grow and shrink flat areas | 1 of 1 | 1 |  |  | nothing |
| Middle line of an area | 1 of 1 | 1 |  |  | nothing |

### Making solids

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Extrude | 23 of 24 | 13 | 2 | 8 | 1 to validate |
| Revolve | 21 of 21 | 20 |  | 1 | nothing |
| Sweep along a path | 18 of 18 | 12 | 5 | 1 | nothing |
| Sweep of a body | 1 of 1 | 1 |  |  | nothing |
| Pipe | 1 of 1 | 1 |  |  | nothing |
| Loft through outlines | 20 of 21 | 11 | 7 | 2 | 1 to write |
| Rib and web | 5 of 5 | 5 |  |  | nothing |
| Hole | 7 of 7 | 7 |  |  | nothing |
| Thread | 5 of 6 | 5 |  |  | 1 to write |
| Coil | 4 of 4 | 4 |  |  | nothing |
| Screw boss | 1 of 1 | 1 |  |  | nothing |
| Box | 1 of 1 |  |  | 1 | nothing |
| Cylinder and cone | 2 of 3 |  |  | 2 | 1 to write |
| Ball | 1 of 2 |  |  | 1 | 1 to write |
| Ring | 1 of 2 |  | 1 |  | 1 to write |
| Elliptical cylinder and cone | 1 of 2 |  |  | 1 | 1 to write |
| Body from flat faces | 1 of 1 |  | 1 |  | nothing |
| Body from curved faces | 4 of 5 | 2 | 1 | 1 | 1 to write |
| Outline carried around another outline | 1 of 1 | 1 |  |  | nothing |
| Mould around a part | 5 of 5 | 5 |  |  | nothing |
| Snap hook and its window | 2 of 2 | 2 |  |  | nothing |
| Lip and groove | 2 of 2 | 2 |  |  | nothing |
| Rest: flat place on a round body | 2 of 2 | 2 |  |  | nothing |
| Field of openings | 4 of 4 | 4 |  |  | nothing |

### Rounding, bevelling, hollowing

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Round edges | 14 of 28 | 7 | 5 | 2 | 14 to write |
| Bevel edges | 7 of 13 |  | 2 | 5 | 6 to write |
| Hollow out | 7 of 9 | 7 |  |  | 2 to write |
| Slant faces | 7 of 7 | 7 |  |  | nothing |

### Joining and cutting

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Join, cut, intersect | 23 of 23 | 13 | 1 | 9 | nothing |
| Divide a body | 6 of 6 | 5 |  | 1 | nothing |
| Divide faces | 3 of 3 | 3 |  |  | nothing |
| Curve in which two bodies cross | 2 of 3 | 2 |  |  | 1 to validate |
| Where two bodies touch | 1 of 1 |  | 1 |  | nothing |
| All pieces that several bodies divide each other into | 4 of 4 | 4 |  |  | nothing |
| Bodies that repeat or share their faces | 1 of 2 | 1 |  |  | 1 to write |

### Pulling and repairing faces

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Which face became which | 1 of 2 |  |  | 1 | 1 to write |
| Push and pull faces | 3 of 3 | 3 |  |  | nothing |
| Move and turn faces | 1 of 1 | 1 |  |  | nothing |
| Replace a face | 1 of 1 | 1 |  |  | nothing |
| Take faces away and close the gap | 3 of 3 | 3 |  |  | nothing |
| One face out of several on the same surface | 1 of 2 |  |  | 1 | 1 to write |
| Is a body valid | 1 of 4 |  |  | 1 | 1 to validate, 2 to write |
| Take faces away and leave the gap | 1 of 1 | 1 |  |  | nothing |

### Surfaces

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Close a border with a surface | 6 of 6 | 6 |  |  | nothing |
| Ruled surface | 2 of 2 | 2 |  |  | nothing |
| Surface at a distance | 2 of 3 | 2 |  |  | 1 to write |
| Thicken a surface to a solid | 2 of 2 | 2 |  |  | nothing |
| Make a surface larger | 1 of 2 | 1 |  |  | 1 to write |
| Trim and untrim a surface | 3 of 3 | 3 |  |  | nothing |
| Sew surfaces together and take them apart | 3 of 3 | 2 | 1 |  | nothing |
| Turn a surface around | 1 of 1 | 1 |  |  | nothing |
| Surface through points or curves | 4 of 4 | 3 | 1 |  | nothing |

### Patterns and places

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Pattern in rows | 9 of 9 | 8 |  | 1 | nothing |
| Pattern around an axis | 7 of 7 | 6 |  | 1 | nothing |
| Pattern along a path | 1 of 1 | 1 |  |  | nothing |
| Mirror | 4 of 4 | 3 | 1 |  | nothing |
| Move and turn | 3 of 4 | 1 |  | 2 | 1 to write |
| Scale | 1 of 3 |  |  | 1 | 2 to write |
| Helping planes, axes and points | 4 of 11 |  |  | 4 | 3 to validate, 4 to write |
| Copies on given places | 8 of 8 | 8 |  |  | nothing |

### Curves and surfaces themselves

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Work on NURBS curves and surfaces | 4 of 6 | 4 |  |  | 1 to validate, 1 to write |
| Simpler curve near a curve | 2 of 3 | 2 |  |  | 1 to write |
| Recognise simple shapes | 1 of 3 |  | 1 |  | 2 to write |
| Nearest points | 2 of 2 | 2 |  |  | nothing |
| Bend, length and direction of curves and surfaces | 4 of 4 | 4 |  |  | nothing |
| Lines and circles that touch others | 3 of 3 | 3 |  |  | nothing |
| Where curves and surfaces meet | 1 of 1 | 1 |  |  | nothing |
| Curve beside a curve | 1 of 1 | 1 |  |  | nothing |
| Curve made longer | 1 of 1 | 1 |  |  | nothing |
| Curve cut, turned around, begun elsewhere | 1 of 1 | 1 |  |  | nothing |
| Spline surface cut, refined, extended, shifted | 7 of 7 | 7 |  |  | nothing |
| Surface as a spline and as Bezier patches | 2 of 2 | 2 |  |  | nothing |
| Bends of a surface | 1 of 1 | 1 |  |  | nothing |

### Measuring

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Volume, area, centre, inertia | 2 of 4 |  | 1 | 1 | 1 to validate, 1 to write |
| Box around a body | 2 of 3 |  | 1 | 1 | 1 to write |
| Smallest distance | 2 of 2 | 1 | 1 |  | nothing |
| Is a point inside | 1 of 2 |  |  | 1 | 1 to validate |
| Do bodies overlap | 1 of 1 |  | 1 |  | nothing |
| Slopes and undercuts of faces | 2 of 2 | 2 |  |  | nothing |

### Views and drawings

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Outline seen from a direction | 2 of 2 | 2 |  |  | nothing |
| Section through a body | 1 of 1 | 1 |  |  | nothing |
| Throw a curve onto a body | 2 of 2 | 2 |  |  | nothing |

### Triangle meshes

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Triangles for a body | 1 of 2 |  |  | 1 | 1 to write |
| Join, cut, intersect meshes | 1 of 2 | 1 |  |  | 1 to write |
| Cut a mesh with a plane | 1 of 2 | 1 |  |  | 1 to write |

### Files

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| STEP | 2 of 4 |  |  | 2 | 2 to write |
| STL | 1 of 3 |  |  | 1 | 2 to write |
| GLB | 1 of 2 |  | 1 |  | 1 to write |
| DXF | 1 of 3 |  | 1 |  | 2 to write |

### Other steps of a document

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Bodies put in from outside | 1 of 3 |  |  | 1 | 2 to write |
| Take a body out of the design | 1 of 1 |  |  | 1 | nothing |

## What is left

### To write: 139 variants

#### Everyday modelling

| Operation | There | Missing |
| --- | ---: | --- |
| Spline through points | 5 of 6 | with a given curvature at an end |
| Edges and faces as sketch curves | 1 of 5 | project an edge onto the plane: lines, circles level and slanted, ellipses, splines; project a whole face or body, with its silhouette; cut of the sketch plane through a body; take a curve of the body into the sketch as it lies in space |
| Rules between curves | 33 of 34 | to a face: point on a face, line on a plane, line parallel to a plane, square to a face |
| Dimensions in a sketch | 13 of 14 | from a point or a line to a face |
| Loft through outlines | 20 of 21 | says when the skin crosses itself between two outlines |
| Thread | 5 of 6 | shown only by its data |
| Cylinder and cone | 2 of 3 | only a slice of it by an angle |
| Ball | 1 of 2 | a slice or a zone of it |
| Ring | 1 of 2 | a slice of it |
| Body from curved faces | 4 of 5 | a face over almost all of a sphere, a face around both tips of a surface |
| Round edges | 14 of 28 | corner of three beside a round face, or with a very sharp angle; corner of three as a soft patch (setback); one rounding that ends in a corner of four or more faces; as wide as a given chord instead of a radius; same bend as the neighbours (G2); different radii on edges that go on into each other; rounding wide enough to cover a whole face beside it, or a hole in it; the ball runs into another part of the body, over a corner of it or into a narrow hollow; end where one face beside the edge goes on into another, or in a face along the edge; beside an almost flat cone, or a face that turns or bends away along the edge; arc whose rounding ends in a slanted face; edges that branch; edge that is almost smooth or almost a knife; without the edges that go on from it (tangent chain switched off) |
| Bevel edges | 7 of 13 | along an ellipse or a spline; beside a face that bends away from the edge, beside a flat cone; corner of three with a round face; end at a round wall, along an arc in a slanted face, or in a corner of four or more faces; corner kinds: mitre, soft patch; different sizes on edges that go on into each other |
| Hollow out | 7 of 9 | faces that vanish inside, corners of four faces that fall apart; round outer edges |
| Which face became which | 1 of 2 | for every step a list: new, changed and lost faces and edges, by number |
| One face out of several on the same surface | 1 of 2 | neighbours on different surfaces become one free surface within a tolerance |
| Is a body valid | 2 of 4 | a body that crosses itself; small faces, short edges, open borders as a list |
| Surface at a distance | 2 of 3 | borders that come to a sharp edge at a slant |
| Make a surface larger | 1 of 2 | up to a given face |
| Move and turn | 3 of 4 | from point to point, two points on two points, align faces |
| Scale | 1 of 3 | evenly, curved bodies more than 1.25 times as large; unevenly: cylinders become elliptical, faces become splines |
| Helping planes, axes and points | 7 of 11 | plane in the middle between two faces, through two edges; plane touching a round face, at an angle or at a point; axis of a cylinder, cone or ring; point at a corner, where two edges, three planes, or an edge and a plane meet; centre of a circle, ball or ring |
| Work on NURBS curves and surfaces | 5 of 6 | periodic curves and surfaces as such |
| Volume, area, centre, inertia | 3 of 4 | a warranted error for each number |
| Box around a body | 2 of 3 | the smallest box in any direction |
| View with hidden lines | nothing | visible and hidden edges of a body from any direction, as exact curves; outlines of round faces (silhouettes); quick version on triangles |
| Triangles for a body | 1 of 2 | with a chosen distance, angle or longest side, coarser and finer |
| Join, cut, intersect meshes | 1 of 2 | meshes from files that are not clean |
| STEP | 2 of 4 | read curves on surfaces, single curves and points; dimensions and tolerances (AP242) |
| STL | 1 of 3 | write as text, with chosen fineness; read, binary and text |
| 3MF | 1 of 2 | read |

#### Often wanted

| Operation | There | Missing |
| --- | ---: | --- |
| Spline pulled by its points | 2 of 3 | as a sketch curve whose length and nearest point can be asked by a program |
| Drawing from a file | nothing | SVG paths as sketch curves; DXF lines, arcs, polylines, splines as sketch curves |
| Emboss and engrave on a face | nothing | on a flat face, raised or sunk; wrapped around a cylinder or a cone; on a free face |
| Elliptical cylinder and cone | 1 of 2 | elliptical cone |
| Convex hull | nothing | of points and of flat-faced bodies, exact; of round bodies (balls, cylinders), with exact round faces |
| Round between faces | nothing | a whole face becomes round (full round); between two faces that do not touch; all edges by a rule: of a face, between faces, all outer or inner ones |
| Repair a damaged body from a file | nothing | order and direction of edges, missing seams, gaps in outlines; faces that look the wrong way; edges and faces that are too small; outlines that cross themselves |
| Simpler curve near a curve | 2 of 3 | smoothest curve with given ends |
| Recognise simple shapes | 1 of 3 | a NURBS curve that is a line, circle or ellipse; a NURBS surface that is a plane, cylinder, cone, ball or ring |
| Shoot a ray at a body | nothing | all faces that a ray meets, in order, exactly |
| Cut a mesh with a plane | 1 of 2 | as outlines |
| Make a body of a mesh | nothing | one flat face for each triangle, neighbours in one plane merged; planes, cylinders, cones, balls recognised; free surfaces laid over it |
| Repair a mesh | nothing | close holes, join points, turn triangles, remove doubles and self-crossings |
| GLB | 1 of 2 | read |
| DXF | 1 of 3 | write splines, layers, dimensions; read |
| Other formats | nothing | IGES in and out; OBJ, PLY, OFF in and out; SVG and PDF out; OpenCascade's own BREP text in and out; SAT, USD out; Fusion's own archive (F3D) |
| Bodies put in from outside | 1 of 3 | a step of one's own with its own settings; parts of another design, linked |

#### Special fields

| Operation | There | Missing |
| --- | ---: | --- |
| Curve that joins two curves smoothly | nothing | same direction at both ends (G1); same bend at both ends (G2) |
| Curves on a face | 1 of 2 | line of constant parameter through a point of a face, linked to it |
| Outline of a body turned around an axis | nothing | largest outline of a turned body, for lathes |
| Find constraints by itself | nothing | proposes constraints and dimensions that fix a drawn sketch |
| Convex hull and Minkowski sum of flat areas | nothing | convex hull of areas; Minkowski sum of two areas |
| Wedge | nothing | box whose upper end is smaller or shifted |
| Half space | 1 of 2 | as a body of its own in a cut |
| Minkowski sum | nothing | of two flat-faced bodies; of a body with a ball (same as an offset with round edges) |
| Round all edges of a body at once | nothing | every outer edge and corner, as rolled over by a ball |
| Bodies that repeat or share their faces | 1 of 2 | cut so that copies fit without a gap |
| Recognise holes, roundings and pockets of a foreign body | nothing | lists of holes, roundings, bevels, pockets with their sizes |
| Other form of the same body | nothing | all faces as NURBS or Bezier patches; faces divided by angle, area, at a seam or at a kink; NURBS faces recognised as planes, cylinders, cones, balls, rings |
| Lay parts out on a plate | nothing | outlines or boxes packed on a plane or in a box, with a gap |
| Plane and middle line of given things | nothing | plane that lies best between many points; the plane in which some edges lie; middle line of a body that looks like a pipe |
| Quality of a surface | nothing | draft angle, bend and smoothness of borders over a whole body; thinnest wall |
| Fewer or better triangles | nothing | fewer triangles within a tolerance; even triangles; smoother surface |
| Parts and face groups of a mesh | nothing | separate pieces, groups of faces by angle, remove some |
| Hollow a mesh | nothing | wall of a given thickness inside or outside a mesh |
| Lattices and volume bodies | nothing | gyroid and strut lattices, by a function in space, as a mesh |
| Flanges | nothing | flat sheet from an outline; along an open line with bends (contour flange); at an edge, with angle, height, relief and corner |
| Sheet between two outlines | nothing | bent or folded in facets |
| Hem | nothing | flat, open, rolled, teardrop, rope, double |
| Fold and unfold | nothing | bend along a line; unfold with K factor, fold back; flat pattern with bend lines; join two sheets by a bend; marks for a press brake |
| Corners and rips | nothing | close or overlap a corner; rip along an edge, a face or between two points; round and bevel corners of the sheet |
| Sculpted bodies | nothing | control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror; as an exact body of spline faces |

### To validate: 19 variants

They are in the code, but no test is noted for them. Take them as not validated.

| Operation | Variant |
| --- | --- |
| Line | in space, off the plane |
| Arc | off the plane of the sketch |
| Spline pulled by its points | degree 3 and 5, open |
| Spline pulled by its points | an exact NURBS curve put into a sketch |
| Curves at a distance | open run of lines and arcs |
| Extrude | from a plane beside the sketch |
| Half space | as a knife that divides a body |
| Curve in which two bodies cross | of two surfaces, a curve and a surface, two curves |
| Is a body valid | edges that lie beside their faces |
| Helping planes, axes and points | plane by a point and a direction |
| Helping planes, axes and points | axis by a line |
| Helping planes, axes and points | axis where two planes meet, axis square to a face at a point |
| Work on NURBS curves and surfaces | circles, ellipses, extruded and revolved surfaces as NURBS |
| Where curves and surfaces cross | two curves |
| Where curves and surfaces cross | curve and surface |
| Where curves and surfaces cross | two surfaces, also where they only touch |
| Volume, area, centre, inertia | moments and main axes of inertia |
| Is a point inside | on a face |
| 3MF | write with names and colours |

### To compare in public: 86 variants

They were compared only for parts that are not public. Each needs a judged case that everybody can run.

### To prove

| Claim | State | By, or next |
| --- | --- | --- |
| Whatever an operation is given, it has no undefined behaviour: it never reads or writes outside of its data | **proved** | every crate |
| Two numbers added give the rounded sum and the exact rest, for numbers up to 2^1000 in size | **proved** | `num: add` |
| The signs on which each decision rests are right: which side of a line, of a plane, of a circle | left | Contracts in `num`, built on `add` |
| Every solid that an operation hands out is closed: each side of each triangle has its partner | left | A type for solids that only a proved check can make, and that every operation returns |
| No operation panics, and every operation comes to an end | left | Contracts for each function, beginning with the lowest crates |
| An operation makes the right shape | left | Not in reach yet: it needs the mathematics of each operation together with its rounding errors. Until then, comparing is the check |

### Known faults: 6 open tests

These tests are left out of the usual run because their answer is wrong or not understood yet.

| Test | What is wrong |
| --- | --- |
| [`equal_bars_whose_facets_do_not_fit`](../kernel/body/tests/measure/measure_solids.rs) | the facets of the two bars do not meet where the true surfaces touch |
| [`a_tip_with_two_joints_close_together`](../kernel/feature/tests/edges/bends.rs) | ended by hand after more than two minutes without a result, nobody has looked for the reason yet |
| [`patterns_open_features`](../kernel/feature/tests/judged_patterns_features.rs) | the judges have one edge where a body touches itself in a line, the kernel two or none |
| [`patterns_open_mirror`](../kernel/feature/tests/judged_patterns_mirror.rs) | the judges count an edge in which two solids meet once, the kernel twice |
| [`patterns_open_places`](../kernel/feature/tests/judged_patterns_places.rs) | the judges cut an edge where another solid of the same body touches a part of it, the kernel does not |
| [`a_side_where_the_surface_turns_by_more_than_a_right_angle_has_no_fold`](../kernel/geom/tests/spline_pieces.rs) | one triangle stands at 106° to the surface; the side would need more points |

### Faults met in the examples: 61 notes

Whoever drew [the examples](../examples) wrote down what the kernel refused or got wrong, in [one file for each operation](../examples/made/faults). Some are serious: a STEP file that another program reads as another shape, without an error; a panic; a call that takes minutes. They were not tried again since, so some may be repaired by now. Read the note of an operation before you rely on it.

## Check it yourself

```
(cd kernel && cargo test --release --workspace)     # what is compared and tested, more than an hour
(cd kernel && RATTLE=/path/to/rattle python3 prove.py prove)     # the proofs that are missing or out of date
python3 tools/validation.py     # this report
```
