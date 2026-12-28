# Files in and out

Bytes in, bytes out: nothing here opens a file, knows the time or draws a random number, so the same input gives the same file. A damaged file has to be an error that says where, not a crash: thousands of files with random damage are tried in `tests/damaged.rs`, which is no proof.

| Module | Reads | Writes |
| --- | --- | --- |
| [`step`](src/step/mod.rs) | AP203, AP214, AP242: solids and surface bodies with exact faces, names, colors, assemblies | AP214, the same; faces without a known surface as flat facets that are marked |
| [`stl`](src/stl.rs) | | binary, all bodies in place |
| [`threemf`](src/threemf.rs) | | core standard 1.3 with names, colors and places |
| [`glb`](src/glb/mod.rs) | | glTF 2.0 with normals, edges and the sizes of the exact faces |
| [`dxf`](src/dxf.rs) | | closed outlines with exact arcs, as AutoCAD R12 has them |
| [`zip`](src/zip.rs) | stored and deflated files | the same |
| [`store`](src/store/mod.rs) | what it writes, checked to the last bit | exact bodies with their names, places and components, every number with all its bits |
| [`png`](src/png.rs) | 8 bits for each part of a colour, grey or not, not interlaced | the same, without the fourth part where all dots are opaque |
| [`json`](src/json.rs) | RFC 8259 | numbers as `JSON.stringify` writes them |
| [`font`](src/font/README.md) | TrueType and OpenType outlines, widths and pair spacing | |

[`sha256`](src/hash.rs) names a file by its content: `io::sha256(&bytes)`, or `io::Sha256` for bytes that come piece by piece.

`glb::Shape::light` takes only as many triangles as a picture needs (`body::light`); the writers below take all of them.

`stl`, `threemf`, `glb` and `step` write a [`Scene`](src/scene.rs): bodies with names and looks, and the places where they stand. An [`Assembly`](src/assembly.rs) beside it says in which components they are, and `step::assembly` writes a product for each of these.

```rust
let step = io::step::read(&bytes)?;               // step.model: products, bodies, faces, edges in millimetres
for repair in &step.repairs { println!("{repair}") }

let bytes = io::threemf::write(&scene, &[("Description", "two brackets")])?;
let made = io::step::model(&scene)?;              // made.notes: bodies that went in as flat facets, and why
// step::bodies(shapes, part, looks) does the same for one body, for a caller who makes the products of a file
let bytes = io::step::write(&made.model, &Header { name: "bracket.step".into(), ..Header::default() })?;
```

A program that ends can leave its bodies in the store, and another one measures them, cuts them or writes other files from them:

```rust
let bytes = io::store::write(&scene, &topologies, Some(&assembly))?;   // topologies: one for each body, from body::topology

let stored = io::store::read(&bytes)?;            // the whole scene, or an error
let step = io::step::model(&stored.scene())?;     // a product for each body, without the components
let now = stored.dressed(looks, &worn)?;          // other looks than those that were stored, and without some of the bodies
if let Some(assembly) = &now.assembly { io::step::assembly(&now.scene, &now.topologies, assembly)?; }
let mut ruler = Ruler::new(stored)?;
ruler.one(("lid", Pick::Face(6)))?;                                       // radius, length, area
ruler.between([("lid", Pick::Face(6)), ("base", Pick::Edge(2))])?;        // distance, that of the centres, angle
```

Three programs show the whole way to a file: [`bracket`, `plate` and `word`](../echoes_kernel/README.md#examples).

`io::exact`, what a STEP file holds, is `body::exact`: the feature functions use it without this crate.

## Limits

- STEP: curves on surfaces (PCURVE), single curves and points, dimensions and tolerances are not read; `Step::left_out` counts what is missing. A place that mirrors or enlarges cannot be written, which is a limit of the format.
- STEP out: a body whose exact faces `body::topology` cannot find is written with flat facets instead of its round faces. `Made::notes` names each such body and the reason.
- STEP out: a face around a closed surface keeps its two borders where no line for a seam runs between its holes. Some programs take it for another part of the surface then. `Made::notes` names the body and the place.
- STEP out: a face on a closed spline surface is written as several faces when it lies across the beginning of its surface wherever that is put, and so is one whose border comes to the same corner at two places of its surface. Together they are the same face; a reader counts more of them.
- STEP out: an edge that ends beside its corner is bent to reach it. From 0.001 mm on `Made::notes` says how far and where.
- STEP out: before a body goes out, the area to the left of its borders is held against the area that its faces have, on surfaces that go around. When other programs would read more than 0.00001 of the body as something else, `Made::notes` says how many faces, where, and both areas. On a spline surface only the side of a border is looked at, and whether it jumps from one place of the surface to another. That happens where a tube meets itself, as at the corner of a closed path: `body::topology` does not list the edge there yet.
- The store is for files that the same program reads again: a file of another version is refused, not converted.
- 3MF: a place cannot mirror. ZIP64, passwords and other packing than deflate are errors.
- PNG: 16 bits for a part, a list of colours and interlaced files are refused. The packing is within a quarter of the size that zlib reaches.

## Tests

[`judge/make_examples.py`](judge/make_examples.py) made the STEP files in `tests/data` with OpenCascade 7.8.1, and [`judge/make_archives.py`](judge/make_archives.py) the archive with Python's zipfile. [`judge/make_pictures.py`](judge/make_pictures.py) made the pictures with Pillow 13.0.0. The hashes are the examples of the standard, and some of Python's hashlib. The other expected values are written down by hand. The test `invented_bodies_for_the_judge` writes the STEP files of the tests to a folder, for another program to check.
