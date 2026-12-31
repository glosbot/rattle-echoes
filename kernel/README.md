# A geometry kernel for solid modelling

Closed solids and surface bodies with exact faces: sketches with constraints, extrude, revolve, loft, sweep, holes, fillet, chamfer, shell, draft, cut, join, intersect, split, measure, and files such as STEP. It is the ground of CAD as Coded Agentic Design: a part is a program that an agent writes, and the kernel answers with an exact solid and its numbers.

Written for the [Rattle](https://github.com/anthropics/rattle) language; the same files compile with Rust (edition 2024, checked with 1.99 nightly). No outside packages, no `unsafe`.

**State: under construction.** A function that is not written yet returns an error that says so, and the README of its crate lists it.

## How it works

A body is a mesh of triangles whose points are 64-bit numbers. Each triangle knows the exact surface it comes from: plane, cylinder, cone, sphere, torus or spline. Cutting and joining work on the mesh, where every decision about a side or an order is computed without rounding. Faces, edges and measures come from the exact surfaces, so a hole in a plate stays a cylinder.

## Crates

A program of yours names one crate, [`echoes_kernel`](echoes_kernel/README.md). It hands on what the others can do and holds no code itself. Each crate may use those above it, never one below or outside this folder.

| Crate | Holds |
| --- | --- |
| [`num`](num) | points, vectors, matrices, signs without rounding errors, the error type |
| [`geom`](geom) | curves and surfaces, nearest points, crossings of two surfaces, facets |
| [`area2d`](area2d) | flat areas: what curves enclose, areas joined, cut and intersected, triangles that fill an area |
| [`body`](body) | solids and surface bodies: cut, join, intersect, split, sections, faces and edges, volume, centre, box, distance, faces divided or turned into splines and back |
| [`sketch`](sketch) | sketch curves and shapes, trimming and offsets, their areas, constraints and dimensions with a solver, letters |
| [`feature`](feature) | extrude, revolve, loft, sweep, holes, ribs and bosses, pattern, mirror, fillet, chamfer, shell, draft, surfaces, work on single faces |
| [`io`](io) | files in and out: STEP, IGES, BREP for exact bodies; STL, OBJ, PLY, OFF, AMF, 3MF, GLB for triangles; DXF and SVG for outlines; USD out; zip, PNG, JSON, TrueType and OpenType fonts, SHA-256 |
| [`drawing`](drawing) | technical drawings: views with hidden lines, sections with hatching, dimensions and signs, sheets with frame and parts list, as SVG, PDF and DXF |
| [`mesh`](mesh) | triangle meshes from files: repair, join and cut also when they are not clean, and exact bodies made from them |
| [`form`](form) | sculpted bodies: a cage of points and faces is pulled, divided and creased, and its smooth surface becomes an exact body of spline faces |
| [`sheet`](sheet) | sheet metal: flanges, hems, corners, rips, punched holes and pressed forms, folded and unfolded, with the flat pattern as DXF |
| [`lattice`](lattice) | a closed mesh of a function in space: gyroid, primitive and diamond skins, lattices of bars, and solids filled with them |
| [`inspect`](inspect) | looking at a finished body, also one from a file: rays, thickness of walls, slant, bend and borders of faces, the check against limits, and which holes, pockets, roundings and bevels it has |
| [`history`](history) | designs as a list of steps with settings and formulas: building only what changed, names of faces that last, undo, variants, steps of one's own, parts of other designs |
| [`echoes_kernel`](echoes_kernel) | all of it under one name, sorted by what one wants to do, and the examples |

[`cases`](cases) holds 141 small solids with exact answers, and in `cases/judged` what OpenCascade and OpenSCAD say about many more bodies, faces and curves.

Lengths are in millimetres, angles in radians, frames are right-handed. Same input, same bits, for one build on one system: no clock, no random seed, no order that depends on threads. Another compiler, operating system or C library may change the last digit of sine, cosine and similar functions, and so of a result.

## Try it

```
cargo run --example bracket                    # an angle bracket: two plates joined, holes cut, one rounding, bracket.step
cargo run --example plate                      # a plate with holes: a drawing, an extrusion, plate.step and plate.stl
cargo run --example letters                    # letters drawn by hand, bevelled
cargo run --example word -- FONT.ttf WORD      # a word in a font of yours, as a 3MF file
cargo run --example constraints                # a sketch that its constraints put right
cargo run --example holes                      # a row of holes cut into a plate
cargo run --example cup                        # a body turned from its cross-section
cargo run --example rail                       # a loft along a rail
cargo run --example edges                      # rounded and bevelled edges
cargo run --example flange                     # a flange with a neck: joined, cut, rounded and bevelled
cargo run --example sections                   # a cut through a body, its shadow, and a circle thrown onto it
cargo run --example moon                       # flat areas: one cut out of another
```

Each is one short file in [`echoes_kernel/examples`](echoes_kernel/examples), and a test compares what it makes with numbers worked out by hand.

## Build and test

With Rust:

```
cargo test --release -p geom          # one crate
cargo test --release --workspace      # all of them, more than an hour
```

For a processor that multiplies and adds in one step (nearly all x86-64 since 2013), `RUSTFLAGS="-C target-feature=+fma"` makes the functions in `num` up to six times as fast. The results are the same without it.

With Rattle, on Linux (x86-64) with Python 3.11 or newer. `RATTLE` names a checkout of Rattle whose compiler is built as `build/rattle`:

```
export RATTLE=/path/to/rattle
python3 build.py test                 # all crates; "test geom" one of them, "test geom circle" the tests with that word
python3 build.py check                # compile everything, start nothing
FAST=yes python3 build.py test        # with all optimizations
```

Rattle builds the crates as they are, with its own library, and each test runs in a process of its own. (A crate that takes a module or a text from outside of its first file's folder is compiled from a copy that holds them, because Rattle doesn't look there.) This says that they compile and pass, **not that they are proved**.

What Rattle refuses although Rust takes it, met so far:

- `include_str!` with a path that a macro puts together. Read the file when the test runs: tests start in the folder of their crate;
- a name for a type without a size, such as `type Row = [f64];`;
- `T: 'static` where `Any` is asked for: write `T: Any`;
- a `static` table that calls a function which is not `const`;
- a field moved out of a struct that also has private fields: clone the field;
- a type parameter that is a `str`, a slice or a `dyn`, also with `?Sized`.

Rattle's `include_str!` turns CR LF at the ends of lines into LF. Rust's leaves them.

## What is proved

`python3 prove.py prove` has Rattle prove each crate, and `python3 proved.py` says which proofs still hold for the code as it is now. [proved.json](proved.json) has the day, the time and the memory of each.

- **For every crate**: its code has no undefined behaviour, whatever it is given. It never reads or writes outside of its data.
- **For `num::add`**: it returns the rounded sum and the exact rest, for numbers up to 2^1000 in size.

It rests on Rattle's compiler and logic, on what the prover keeps on the disk while it works, on the contracts of Rattle's library, which are not checked here, and on the crates below. It does not say that a shape is right, that nothing panics, or that a function ends. Whether shapes are right is compared with other programs. What we want to prove next: [claims.toml](claims.toml).

A contract stands in a `.rt` file, which Rust doesn't read: change `num/src/digits.rt`, and `python3 prove.py rust` writes `digits.rs` from it.

## Source from other projects

`num/src/functions` holds source from other projects, under their licences: [its notice](num/third_party/NOTICE) names them. `pair.rs` in it is written after steps that Knuth and Dekker published, by somebody who had read Rattle's version. Rattle's notice says that its version follows the QD library, whose authors ask commercial users to write to them.

How to change it: [CONTRIBUTING.md](CONTRIBUTING.md). What changed: [CHANGELOG.md](CHANGELOG.md).
