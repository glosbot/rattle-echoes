# Files in and out

Bytes in, bytes out: nothing here opens a file, knows the time or draws a random number, so the same input gives the same file. A damaged file has to be an error that says where, not a crash: thousands of files with random damage are tried in `tests/damaged.rs` and `tests/mesh_files/damaged.rs`, which is no proof.

| Module | Reads | Writes |
| --- | --- | --- |
| [`step`](src/step/mod.rs) | AP203, AP214, AP242: solids and surface bodies with every kind of curve and surface, names, colors, assemblies; layers, materials, properties, single curves and points, dimensions and tolerances | AP214, the same, with dimensions and tolerances as AP242 has them; faces without a known surface as flat facets that are marked |
| [`iges`](src/iges/mod.rs) | IGES 5.3: solids (186), trimmed and bounded surfaces (144, 143) that are sewn together, solids made of simple ones (150 to 184), parts at places and in patterns (308, 408, 412, 414, 430), every curve and surface from 100 to 198, names, colors, all units | the same as solids or as trimmed surfaces, with parts, names, colors, loose curves and points |
| [`brep`](src/brep/mod.rs) | the text format of OpenCascade, versions 1 to 3, with every curve and surface that it knows | version 1, with parts at their places |
| [`stl`](src/stl.rs) | binary and text, several bodies, colours in the spare bytes | the same in every unit, as coarse as one likes (`Fineness`), all bodies in one file or each in its own |
| [`obj`](src/obj.rs) | groups, polygons, normals, places on pictures, materials from MTL | the same |
| [`ply`](src/ply.rs) | text, binary in both orders of bytes; polygons, strips, colours, normals | the same three forms |
| [`off`](src/off.rs) | polygons and colours | the same |
| [`amf`](src/amf.rs) | units, volumes, materials, constellations, packed or not | the same |
| [`threemf`](src/threemf/mod.rs) | core standard 1.3, materials, production, slices, beam lattices; the triangles as a `Model` or all that the file says as a `Package` | exact bodies with names, colors and places; a `Model`; a `Package` with every extension that is read |
| [`glb`](src/glb/mod.rs) | GLB and glTF 2.0 with nodes, looks, pictures, colours, strips, replaced (sparse) and short numbers | exact bodies with normals, edges and the sizes of the faces; a `Model` in metres with y up, as GLB or as text |
| [`usd`](src/usd/mod.rs) | | USD as text (`.usda`) and packed (`.usdz`): meshes with normals, names, looks, places and components |
| [`svg`](src/svg/mod.rs) | paths, shapes, groups, `use`, transforms, units and simple styles as exact lines, arcs, ellipses and Bézier curves; the areas that are painted, or a sketch | curves and outlines, exact up to cubic Bézier curves |
| [`dxf`](src/dxf.rs) | text and binary, tried with releases 12, 2000, 2010 and 2018: curves, polylines with bulges, hatches, words, dimensions, blocks, layers, units | releases 12, 2000 and 2004, text and binary, the same; closed outlines alone in the plainest form |
| [`zip`](src/zip.rs) | stored files, deflate and Deflate64, also beyond 4 GB (ZIP64) | stored files and deflate, ZIP64 only where it is needed |
| [`store`](src/store/mod.rs) | what it writes, checked to the last bit | exact bodies with their names, places and components, every number with all its bits |
| [`png`](src/png.rs) | every kind: 1 to 16 bits, grey, colours, lists of colours, clear parts, interlaced | 8 bits for each part, without the fourth one where all dots are opaque |
| [`json`](src/json.rs) | RFC 8259 | numbers as `JSON.stringify` writes them |
| [`font`](src/font/README.md) | TrueType and OpenType outlines, widths and pair spacing | |

[`f3d::refuse`](src/f3d.rs) says that a file is Fusion's own archive, which only its maker reads.

[`sha256`](src/hash.rs) names a file by its content: `io::sha256(&bytes)`, or `io::Sha256` for bytes that come piece by piece.

`glb::Shape::light` takes only as many triangles as a picture needs (`body::light`); the writers below take all of them.

`stl`, `threemf`, `glb`, `usd` and `step` write a [`Scene`](src/scene.rs): bodies with names and looks, and the places where they stand. An [`Assembly`](src/assembly.rs) beside it says in which components they are, and `step::assembly` writes a product for each of these, `usd::write_assembly` a group.

```rust
let step = io::step::read(&bytes)?;               // step.model: products, bodies, faces, edges in millimetres
for repair in &step.repairs { println!("{repair}") }

let bytes = io::threemf::write(&scene, &[("Description", "two brackets")])?;
let made = io::step::model(&scene)?;              // made.notes: bodies that went in as flat facets, and why
// step::bodies(shapes, part, looks) does the same for one body, for a caller who makes the products of a file
let bytes = io::step::write(&made.model, &Header { name: "bracket.step".into(), ..Header::default() })?;
```

`iges` and `brep` take the same exact model as `step`:

```rust
let made = io::step::model(&scene)?;
let file = Iges { model: made.model, form: Form::Faces, unit: Unit::Inch, ..Iges::default() };
let bytes = io::iges::write(&file)?;              // Form::Solids is the default, and so are millimetres
let back = io::iges::read(&bytes)?;               // back.model, back.loose, back.left_out, back.repairs
let bytes = io::brep::write(&Brep { model: back.model, ..Brep::default() })?;     // no names, no colors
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

A DXF drawing becomes sketch curves and areas, and a sketch or a flat face a drawing:

```rust
let drawing = io::dxf::read(&bytes)?;             // in millimetres; drawing.left_out: what it cannot hold, and why
let choice = Choice { layers: Some(&["CUT"]), ..Choice::default() };
let sketch = drawing.sketch(&choice)?;            // blocks taken apart, ends joined; sketch.loose: where one is open
let areas = sketch.filled()?;                     // outlines, holes and islands
let width = drawing.measured("width", &choice)?;  // the dimension with this word in place of its size
let words = text.areas(&face)?;                   // a text of the drawing as areas, with a font from `io::font`

let drawing = Document::of_borders(&area.borders, "CUT")?;   // from `sketch::area_of_face`, `Document::of_sketch`, or by hand
let bytes = drawing.write(&How { version: Version::R12, lines: Some(0.01), ..How::default() })?;
Triangles from elsewhere come as a [`Model`](src/model/mod.rs), whatever the format, and go out as one:

```rust
let model = io::ply::read(&bytes, Unit::Inch)?.placed(&io::model::Y_UP);   // parts with points and triangles in mm, looks, places
let body = model.joined()?.body();                                        // a body with flat facets
let text = io::stl::write_model(&model, &stl::Options { text: true, ..Default::default() })?;
let svg = io::svg::read(&bytes, &svg::Way::default())?;                   // svg.shapes[0].areas()?, or svg.drawing()
```

Three programs show the whole way to a file: [`bracket`, `plate` and `word`](../echoes_kernel/README.md#examples).

`io::exact`, what a STEP file holds, is `body::exact`: the feature functions use it without this crate.

## Limits

- STEP: `read` refuses a body whose borders or shells do not hang together. `read_damaged` hands it on as it is, for `body::heal`.
- STEP in: an OFFSET_SURFACE without an exact form becomes a spline within 0.000001 mm. Not read, and counted in `Step::left_out`: meshes (TESSELLATED_...), kinematics and machining features. A place that mirrors is kept as a place; `step::unmirrored` makes a mirrored body for it.
- STEP in: borders that run the wrong way round, solids that look inwards and sheets with three faces at an edge are put right, and `Step::repairs` names each. A face whose border crosses itself, as OpenCascade's fillets sometimes write one, is refused by `body::faces::body`.
- STEP out: a face around both tips of a surface, such as the skin of a lemon, gets a seam from tip to tip. OpenCascade reads such a file right, but not the one that it writes itself.
- STEP dimensions, tolerances and datums (`step::pmi`, AP242) are read into `Step::extra.pmi` and written by `write_with`. Not held: the path of a dimension with a path, the direction of a run-out zone, zones whose width varies, relations between tolerances (composite frames), letters and filled areas of drawn notes (their lines are read); `Step::left_out` counts them. Drawn lines are written as exact curves, not tessellated. OpenCascade 7.8.1 reads all that is written here except a tolerance with a unit basis or an unequally disposed zone, and, as with its own files, the number of digits, least and largest sizes and the largest value of a tolerance. The words for a theoretical and an auxiliary size, a datum modifier with a value and the area of a unit basis are written as the standard has them and have been checked against no other program.
- STEP: a place that mirrors or enlarges cannot be written, which is a limit of the format. Curves on surfaces (PCURVE) are not written.
- STEP, beside the bodies: hidden or layered single uses of a part, and properties of them, are not kept; `Step::left_out` counts them. A layer or an invisibility of a whole part is read back as the part; OpenCascade sees its bodies. A property that a program of yours names like a checking value (`volume measure` with a volume) is written as one. Curves and points are written product by product, so their order is that of the products. A file of a third edition that keeps shapes in other files is read without them. OpenCascade writes densities with units that are none (gram³·m²); they are taken as g/cm³, as it means them.
- STEP with `Reading::keep_going`: where the units of a part cannot be read, those of another part, or millimetres, are taken, and `Step::repairs` says so.
- STEP out: a body whose exact faces `body::topology` cannot find is written with flat facets instead of its round faces. `Made::notes` names each such body and the reason.
- STEP out: a face around a closed surface keeps its two borders where no line for a seam runs between its holes. Some programs take it for another part of the surface then. `Made::notes` names the body and the place.
- STEP out: a face on a closed spline surface is written as several faces when it lies across the beginning of its surface wherever that is put, and so is one whose border comes to the same corner at two places of its surface. Together they are the same face; a reader counts more of them.
- STEP out: an edge that ends beside its corner is bent to reach it. From 0.001 mm on `Made::notes` says how far and where. More than 0.01 mm is above what the car industry allows, and the note says so: a part that comes from another program can be like that. An edge more than 0.02 mm beside its corner or one of its faces is an error with the place, in `model` and in `write`: no file with such a gap leaves the kernel, and none says that it is more exact than it is.
- STEP out: an edge that runs more than 0.0005 mm beside one of its two faces is laid again as a spline through more places, each moved onto both faces, when that brings it closer.
- STEP out: a lemon or an apple, a whole ring whose tube crosses its axis, has a seam from tip to tip; without it a file would name the ring that goes through itself. A body turned from an ellipse, from tip to tip, has one, too, and an edge that runs through a tip gets a corner there.
- STEP out: before a body goes out, the area to the left of its borders is held against the area that its faces have, on surfaces that go around. When other programs would read more than 0.00001 of the body as something else, `Made::notes` says how many faces, where, and both areas. On a spline surface only the side of a border is looked at, and whether it jumps from one place of the surface to another. That happens where a tube meets itself, as at the corner of a closed path: `body::topology` does not list the edge there yet.
- IGES and BREP: a part that is mirrored or enlarged is written with shapes of its own, because other programs lose it or turn it inside out. One that is stretched unevenly or skewed is an error. Two bodies that share an edge or a face get one each.
- IGES and BREP in: a curve or surface that the kernel does not have, such as a hyperbola or an offset surface, becomes a spline within 0.0000001 mm. Curves on surfaces are used where a file has no curve in space.
- IGES in: faces are sewn where their borders are at most 0.001 mm apart, or as far as the file itself says, but never more than 0.05 mm. Within a group of faces a closed skin inside another is taken for its hollow, because the files of OpenCascade do not say it. A curve beside another one whose distance changes (130), the compressed and the binary form are errors. Notes, dimensions, views and drawings are counted in `Iges::left_out`.
- IGES out: an ellipse that is a whole turn and does not begin on its longer axis goes out as an exact spline, because OpenCascade reads it wrongly.
- BREP in: triangles beside exact faces are not read, and a body that has nothing else is counted in `Brep::left_out`. The binary form is an error.
- DXF: bodies in the closed format ACIS, pictures, tolerances, multiple leaders and tables beyond their picture are not read; `Document::left_out` counts them with the reason and the first place. Of an `MTEXT` the words stay, not the fonts and colours within them. Line types with words between their dashes keep the dashes.
- DXF: a spline that has only the points on it (no knots) gets the curve that drawing programs usually lay through them, and a note in `left_out`.
- DXF: a file does not name its units, as many do not: then its numbers are millimetres and `Document::units` says `None`. `read_in` takes others.
- DXF out: release 12 has no splines, ellipses, hatches, paragraphs, leaders or endless lines. Splines and ellipses go out as straight lines with `How::lines`; the others are refused, and so are colours of red, green and blue before release 2004.
- DXF out: an arc is written counter-clockwise, a mesh as its single flat pieces, and an ellipse in a hatch as an exact spline: they come back as these. Handles, extended data and the looks of dimension styles are not kept.
- The store is for files that the same program reads again: a file of another version is refused, not converted.
- USD: triangles, no exact faces and no lines for the edges. A point has 32 bits for each number, counted from the middle of the body when that is far from the origin; a body of 16 m is within 0.0005 mm, a larger one is not. The text takes about 150 bytes for each triangle, and a `.usdz` packs nothing. USD is not read, and its binary form (`.usdc`), which some viewers of phones want inside of a `.usdz`, is not written.
- SAT is neither read nor written: `sat::write` ends in `Fault::Missing`, because we have no description of the format that we may use.
- 3MF: a place cannot mirror. A solid has to be closed, and only the facts that the core of the standard names can be written. Encrypted files, bodies as functions and shifted surfaces are refused where the file needs them. Colours inside slices are left out.
- glTF: packed numbers (Draco, meshopt) are refused; movements, bones and what a surface is made of beyond colour, metal and roughness are named in `Model::left_out`.
- SVG: words, pictures, patterns, clipping and masks are left out, and `Svg::left_out` says so. Rules of a style sheet that depend on where an element stands do not count. Nothing may lie farther out than 10 km.
- Zip: passwords and other packing than deflate are errors.
- PNG: 16 bits become 8. What a file says about gamma and colour spaces is not applied.

## Tests

The files of `usd` are read back in `tests/usd` by a reader that was written after the published format alone. [`tests/usd/check.py`](tests/usd/check.py) reads them with the format's own library, `usd-core` from PyPI, and holds its numbers against ours.
The files in `tests/iges/data` and `tests/brep/data` come from [`make.py`](../cases/judges/ops/iges_help/make.py): `occt` and `kinds` were written by OpenCascade 7.8.1, `made` by hand after the standard. `ours` is what this crate writes, for OpenCascade to read. What it says about them: [`cases/judged`](../cases/judged), the files `iges_*`.

[`judge/make_examples.py`](judge/make_examples.py) made the STEP files in `tests/data` with OpenCascade 7.8.1, and [`judge/make_archives.py`](judge/make_archives.py) the archive with Python's zipfile. [`judge/make_pictures.py`](judge/make_pictures.py) made the pictures with Pillow 13.0.0. [`tests/dxf/files/make.py`](tests/dxf/files/make.py) made the DXF files beside it with ezdxf 1.4.5. The files of triangles in `tests/data/meshes` come from OpenSCAD, OpenCascade, trimesh and meshio ([`judge/make_meshes.py`](judge/make_meshes.py)), some from our own writers (`own_*`), one from hand (`hand_stairs.obj`), and seven have a fault ([`judge/make_broken.py`](judge/make_broken.py)); the SVG files in `tests/data/outlines` are written by hand in [`judge/make_outlines.py`](judge/make_outlines.py). `tests/judged_mesh_files.rs` compares all of them with the judges; [`judge/check_gltf.py`](judge/check_gltf.py) and [`judge/check_outlines.py`](judge/check_outlines.py) let two more programs read what we write. `tests/large_meshes.rs` takes the time for five million triangles: every format writes and reads them within seven seconds each. The hashes are the examples of the standard, and some of Python's hashlib. The other expected values are written down by hand. The test `invented_bodies_for_the_judge` writes the STEP files of the tests to a folder, for another program to check.
