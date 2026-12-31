# Validation report

What of the kernel, version 0.2.0, is validated, what is proved, and what is left. Written by a program from [the list of operations](operations.md), [the noted proofs](../kernel/proved.json), [the claims](../kernel/claims.toml) and the tests. [How to keep it right](../.agent/specs/04_validation_report.md).

[In short](#in-short) · [what the words mean](#what-the-words-mean) · [proofs](#proofs) · [validated operations](#validated-operations) · [what is left](#what-is-left) · [check it yourself](#check-it-yourself)

## In short

|  | Now | Left |
| --- | ---: | --- |
| Operations with every variant written and validated | **156** of 157 | 1 |
| Operations with at least one validated variant | **157** of 157 | 0 not begun |
| Variants written | **672** of 674 | 2 |
| Variants validated, of those written | **672** of 672 | 0 |
| Crates proved to have no undefined behaviour | **15** of 15 | 0 |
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
| `num` | 3,045 | **proved** | `add` | 2026-12-30 | 8 s | 1.3 GB |
| `geom` | 23,197 | **proved** |  | 2026-12-30 | 2 min | 5.1 GB |
| `area2d` | 5,637 | **proved** |  | 2026-12-30 | 37 s | 2.3 GB |
| `body` | 51,698 | **proved** |  | 2026-12-30 | 23 min | 10.3 GB |
| `sketch` | 21,585 | **proved** |  | 2026-12-30 | 2 min | 5.3 GB |
| `feature` | 85,644 | **proved** |  | 2026-12-31 | 58 min | 16.0 GB |
| `io` | 50,001 | **proved** |  | 2026-12-31 | 18 min | 9.6 GB |
| `mesh` | 12,715 | **proved** |  | 2026-12-31 | 111 s | 4.5 GB |
| `lattice` | 3,769 | **proved** |  | 2026-12-31 | 52 s | 2.3 GB |
| `inspect` | 7,047 | **proved** |  | 2026-12-31 | 61 s | 2.8 GB |
| `drawing` | 11,051 | **proved** |  | 2026-12-31 | 83 s | 3.2 GB |
| `sheet` | 6,008 | **proved** |  | 2026-12-31 | 55 s | 2.6 GB |
| `form` | 9,200 | **proved** |  | 2026-12-31 | 85 s | 3.6 GB |
| `history` | 6,250 | **proved** |  | 2026-12-31 | 72 s | 3.2 GB |
| `echoes_kernel` | 344 | **proved** |  | 2026-12-31 | 35 s | 1.7 GB |

A proof rests on Rattle's compiler and logic, on the contracts of Rattle's library, which are not checked here, and on the crates below. Times are those of a laptop with six threads, and the memory counts what lay in its swap file. It speaks about exactly the code it was made for: when that changes, this table says "out of date".

## Validated operations

How many variants of each operation are validated, and by what. Which ones, and by which test: [the list](operations.md).

### Sketch: curves

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Point | 1 of 1 |  |  | 1 | nothing |
| Line | 3 of 3 | 2 |  | 1 | nothing |
| Rectangle | 3 of 3 | 2 |  | 1 | nothing |
| Regular polygon | 2 of 2 | 2 |  |  | nothing |
| Slot | 2 of 2 | 2 |  |  | nothing |
| Circle | 5 of 5 | 4 |  | 1 | nothing |
| Arc | 5 of 5 | 3 |  | 2 | nothing |
| Ellipse | 2 of 2 | 2 |  |  | nothing |
| Conic arc (parabola, hyperbola, by rho) | 3 of 3 | 3 |  |  | nothing |
| Spline through points | 6 of 6 | 4 |  | 2 | nothing |
| Spline pulled by its points | 3 of 3 | 3 |  |  | nothing |
| Curve that joins two curves smoothly | 2 of 2 | 2 |  |  | nothing |
| Helix and spiral | 3 of 3 | 3 |  |  | nothing |
| Curves on a face | 2 of 2 | 1 | 1 |  | nothing |
| Letters | 16 of 16 | 13 |  | 3 | nothing |
| Drawing from a file | 2 of 2 | 2 |  |  | nothing |

### Sketch: changing curves

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Round a corner of a sketch | 3 of 3 | 2 |  | 1 | nothing |
| Bevel a corner of a sketch | 1 of 1 | 1 |  |  | nothing |
| Trim, extend and break curves | 4 of 4 | 4 |  |  | nothing |
| Curves at a distance | 10 of 10 | 9 |  | 1 | nothing |
| Move, copy, turn and scale curves | 4 of 4 | 4 |  |  | nothing |
| Mirror and patterns in a sketch | 3 of 3 | 3 |  |  | nothing |
| Edges and faces as sketch curves | 5 of 5 | 4 |  | 1 | nothing |
| Curves of a sketch thrown onto a face | 3 of 3 | 3 |  |  | nothing |
| Outline of a body turned around an axis | 1 of 1 | 1 |  |  | nothing |
| Find constraints by itself | 1 of 1 | 1 |  |  | nothing |

### Sketch: rules and dimensions

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Rules between curves | 34 of 34 | 25 | 2 | 7 | nothing |
| Dimensions in a sketch | 14 of 14 | 11 | 1 | 2 | nothing |
| Solving | 2 of 2 |  | 1 | 1 | nothing |

### Flat areas

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Areas between curves (profiles) | 8 of 8 | 1 | 1 | 6 | nothing |
| Join, cut and intersect flat areas | 1 of 1 |  | 1 |  | nothing |
| Grow and shrink flat areas | 1 of 1 | 1 |  |  | nothing |
| Convex hull and Minkowski sum of flat areas | 2 of 2 | 2 |  |  | nothing |
| Middle line of an area | 1 of 1 | 1 |  |  | nothing |

### Making solids

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Extrude | 25 of 25 | 17 |  | 8 | nothing |
| Revolve | 21 of 21 | 20 |  | 1 | nothing |
| Sweep along a path | 21 of 21 | 20 |  | 1 | nothing |
| Sweep of a body | 1 of 1 | 1 |  |  | nothing |
| Pipe | 6 of 6 | 6 |  |  | nothing |
| Loft through outlines | 22 of 22 | 18 | 2 | 2 | nothing |
| Rib and web | 5 of 5 | 5 |  |  | nothing |
| Hole | 7 of 7 | 7 |  |  | nothing |
| Thread | 6 of 6 | 6 |  |  | nothing |
| Coil | 4 of 4 | 4 |  |  | nothing |
| Emboss and engrave on a face | 3 of 3 | 3 |  |  | nothing |
| Screw boss | 1 of 1 | 1 |  |  | nothing |
| Box | 1 of 1 |  |  | 1 | nothing |
| Wedge | 3 of 3 | 3 |  |  | nothing |
| Cylinder and cone | 3 of 3 | 1 |  | 2 | nothing |
| Ball | 2 of 2 | 1 |  | 1 | nothing |
| Ring | 3 of 3 | 3 |  |  | nothing |
| Elliptical cylinder and cone | 2 of 2 | 1 |  | 1 | nothing |
| Half space | 2 of 2 | 2 |  |  | nothing |
| Body from flat faces | 3 of 3 | 2 | 1 |  | nothing |
| Body from curved faces | 6 of 6 | 5 |  | 1 | nothing |
| Convex hull | 2 of 2 | 2 |  |  | nothing |
| Minkowski sum | 2 of 2 | 2 |  |  | nothing |
| Outline carried around another outline | 1 of 1 | 1 |  |  | nothing |
| Mould around a part | 5 of 5 | 5 |  |  | nothing |
| Snap hook and its window | 2 of 2 | 2 |  |  | nothing |
| Lip and groove | 2 of 2 | 2 |  |  | nothing |
| Rest: flat place on a round body | 2 of 2 | 2 |  |  | nothing |
| Field of openings | 4 of 4 | 4 |  |  | nothing |
| Change the shape of a body | 6 of 6 | 6 |  |  | nothing |

### Rounding, bevelling, hollowing

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Round edges | 28 of 28 | 23 | 3 | 2 | nothing |
| Round between faces | 3 of 3 | 3 |  |  | nothing |
| Bevel edges | 13 of 13 | 8 |  | 5 | nothing |
| Hollow out | 9 of 9 | 9 |  |  | nothing |
| Slant faces | 7 of 7 | 7 |  |  | nothing |
| Round all edges of a body at once | 1 of 1 | 1 |  |  | nothing |

### Joining and cutting

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Join, cut, intersect | 23 of 23 | 18 |  | 5 | nothing |
| Divide a body | 6 of 6 | 5 |  | 1 | nothing |
| Divide faces | 3 of 3 | 3 |  |  | nothing |
| Curve in which two bodies cross | 3 of 3 | 3 |  |  | nothing |
| Where two bodies touch | 1 of 1 | 1 |  |  | nothing |
| All pieces that several bodies divide each other into | 4 of 4 | 4 |  |  | nothing |
| Bodies that repeat or share their faces | 2 of 2 | 2 |  |  | nothing |

### Pulling and repairing faces

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Which face became which | 2 of 2 | 1 |  | 1 | nothing |
| Push and pull faces | 3 of 3 | 3 |  |  | nothing |
| Move and turn faces | 1 of 1 | 1 |  |  | nothing |
| Replace a face | 1 of 1 | 1 |  |  | nothing |
| Take faces away and close the gap | 3 of 3 | 3 |  |  | nothing |
| One face out of several on the same surface | 2 of 2 | 1 |  | 1 | nothing |
| Recognise holes, roundings and pockets of a foreign body | 1 of 1 | 1 |  |  | nothing |
| Repair a damaged body from a file | 4 of 4 | 4 |  |  | nothing |
| Is a body valid | 4 of 4 | 3 |  | 1 | nothing |
| Other form of the same body | 3 of 3 | 3 |  |  | nothing |
| Take faces away and leave the gap | 1 of 1 | 1 |  |  | nothing |

### Surfaces

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Close a border with a surface | 6 of 6 | 6 |  |  | nothing |
| Ruled surface | 2 of 2 | 2 |  |  | nothing |
| Surface at a distance | 3 of 3 | 3 |  |  | nothing |
| Thicken a surface to a solid | 2 of 2 | 2 |  |  | nothing |
| Make a surface larger | 2 of 2 | 2 |  |  | nothing |
| Trim and untrim a surface | 3 of 3 | 3 |  |  | nothing |
| Sew surfaces together and take them apart | 3 of 3 | 3 |  |  | nothing |
| Turn a surface around | 1 of 1 | 1 |  |  | nothing |
| Surface through points or curves | 4 of 4 | 3 | 1 |  | nothing |

### Patterns and places

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Pattern in rows | 9 of 9 | 8 |  | 1 | nothing |
| Pattern around an axis | 7 of 7 | 6 |  | 1 | nothing |
| Pattern along a path | 1 of 1 | 1 |  |  | nothing |
| Mirror | 4 of 4 | 4 |  |  | nothing |
| Move and turn | 4 of 4 | 2 |  | 2 | nothing |
| Scale | 3 of 3 | 2 |  | 1 | nothing |
| Lay parts out on a plate | 1 of 1 | 1 |  |  | nothing |
| Helping planes, axes and points | 11 of 11 | 7 |  | 4 | nothing |
| Copies on given places | 8 of 8 | 8 |  |  | nothing |

### Curves and surfaces themselves

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Plane and middle line of given things | 2 of 2 | 2 |  |  | nothing |
| Work on NURBS curves and surfaces | 6 of 6 | 6 |  |  | nothing |
| Simpler curve near a curve | 3 of 3 | 3 |  |  | nothing |
| Recognise simple shapes | 3 of 3 | 2 | 1 |  | nothing |
| Nearest points | 2 of 2 | 2 |  |  | nothing |
| Where curves and surfaces cross | 3 of 3 | 3 |  |  | nothing |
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
| Volume, area, centre, inertia | 4 of 4 | 3 |  | 1 | nothing |
| Box around a body | 3 of 3 | 2 |  | 1 | nothing |
| Smallest distance | 3 of 3 | 3 |  |  | nothing |
| Is a point inside | 2 of 2 | 1 |  | 1 | nothing |
| Shoot a ray at a body | 1 of 1 | 1 |  |  | nothing |
| Do bodies overlap | 2 of 2 | 2 |  |  | nothing |
| Quality of a surface | 2 of 2 | 2 |  |  | nothing |
| Slopes and undercuts of faces | 2 of 2 | 2 |  |  | nothing |

### Views and drawings

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| View with hidden lines | 4 of 4 | 4 |  |  | nothing |
| Outline seen from a direction | 2 of 2 | 2 |  |  | nothing |
| Section through a body | 1 of 1 | 1 |  |  | nothing |
| Throw a curve onto a body | 2 of 2 | 2 |  |  | nothing |

### Triangle meshes

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Triangles for a body | 2 of 2 | 1 |  | 1 | nothing |
| Join, cut, intersect meshes | 2 of 2 | 2 |  |  | nothing |
| Cut a mesh with a plane | 2 of 2 | 2 |  |  | nothing |
| Make a body of a mesh | 3 of 3 | 3 |  |  | nothing |
| Repair a mesh | 1 of 1 | 1 |  |  | nothing |
| Fewer or better triangles | 3 of 3 | 3 |  |  | nothing |
| Parts and face groups of a mesh | 1 of 1 | 1 |  |  | nothing |
| Hollow a mesh | 1 of 1 | 1 |  |  | nothing |
| Lattices and volume bodies | 1 of 1 | 1 |  |  | nothing |

### Files

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| STEP | 19 of 19 | 18 |  | 1 | nothing |
| STL | 3 of 3 | 2 |  | 1 | nothing |
| 3MF | 2 of 2 | 2 |  |  | nothing |
| GLB | 2 of 2 | 1 | 1 |  | nothing |
| DXF | 3 of 3 | 3 |  |  | nothing |
| Other formats | 5 of 7 | 4 | 1 |  | 2 to write |

### Sheet metal

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Flanges | 3 of 3 | 3 |  |  | nothing |
| Sheet between two outlines | 1 of 1 | 1 |  |  | nothing |
| Hem | 1 of 1 | 1 |  |  | nothing |
| Fold and unfold | 5 of 5 | 5 |  |  | nothing |
| Corners and rips | 3 of 3 | 3 |  |  | nothing |
| Punches and pressed forms | 2 of 2 | 2 |  |  | nothing |

### Free forms by hand

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Sculpted bodies | 2 of 2 | 2 |  |  | nothing |

### Other steps of a document

| Operation | Validated | Compared | Own test | Elsewhere | Left |
| --- | ---: | ---: | ---: | ---: | --- |
| Bodies put in from outside | 3 of 3 | 2 |  | 1 | nothing |
| Take a body out of the design | 1 of 1 |  |  | 1 | nothing |

## What is left

### To write: 2 variants

#### Often wanted

| Operation | There | Missing |
| --- | ---: | --- |
| Other formats | 5 of 7 | SAT out; Fusion's own archive (F3D) |

### To validate: 0 variants

They are in the code, but no test is noted for them. Take them as not validated.

| Operation | Variant |
| --- | --- |

### To compare in public: 81 variants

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

### Known faults: 1 open tests

These tests are left out of the usual run because their answer is wrong or not understood yet.

| Test | What is wrong |
| --- | --- |
| [`helpers_open_thread`](../kernel/feature/tests/judged_helpers_places.rs) | the arcs of taper pipe threads have the radius of the parallel ones (examples/made/faults/thread.md) |

### Faults met in the examples: 40 notes

Whoever drew [the examples](../examples) wrote down what the kernel refused or got wrong, in [one file for each operation](../examples/made/faults). Some are serious: a STEP file that another program reads as another shape, without an error; a panic; a call that takes minutes. They were not tried again since, so some may be repaired by now. Read the note of an operation before you rely on it.

## Check it yourself

```
(cd kernel && cargo test --release --workspace)     # what is compared and tested, more than an hour
(cd kernel && RATTLE=/path/to/rattle python3 prove.py prove)     # the proofs that are missing or out of date
python3 tools/validation.py     # this report
```
