# fusion: Autodesk Fusion's names in Rust

About 800 functions such as `Sketches.add` or `ExtrudeFeatures.createInput`, so that a design that was written for Autodesk Fusion can be written in Rust line by line, and built without that program. This crate is independent work that follows the order and the names of a well-known program's interface; it does not belong to Autodesk, and Autodesk has neither made nor checked it.

Lengths are in centimetres and angles in radians here, as in Fusion. Below this crate, in [`design`](../design) and the [kernel](../../kernel), everything is in millimetres; the change is made in the functions here.

A design does not call these functions itself but the typed ones of [`cad`](../cad), which have the same names.

## The shape

- Every class is a type: `Sketch`, `ExtrudeFeatures`. It has all functions of the class above it as well. A name in Rust is Fusion's name written the Rust way: `createInput` is `create_input`, `isSolid = x` is `set_is_solid(x)`. A name that is a word of Rust itself ends with `_`: `move_`.
- Every class has a table with a row for each of its names: `table!(fusion, "Sketch", Some(&BASE), &[rows])`. Callers by name go through `table::{get_property, set_property, call_method, call_static, constant}`. It is a macro only because Rattle's compiler refuses a list that is made inside a call in a `static`.
- An object is `Base`: its class, what it stands for (`Item`) and the `App`. Copies stand for the same thing. A collection stands for its owner: `BRepFaces` for a body, `Timeline` and `Application` for the design.
- Something seen through an occurrence keeps the way to it (`through()`), and so does all that is reached from it. It answers in the coordinates of the component where that way begins, mostly the root, and without a way in its own.
- Inputs of features hold their properties under Fusion's own names: `field`, `set_field`. Names that begin with `_` are our own notes. Where several functions fill an input, `choose` keeps the last one and `chosen` reads it.
- Faces, edges and corners belong to one version of their body. After the body changed they are refused.

## Errors and health

- Every function returns a `Result`. Nothing is made up: what is not written says `missing`, with its name and the crate that it waits for. `limit` is what our kernel cannot do although the design makes sense, `refused` what Fusion would refuse as well, `argument` a value that does not fit, `broken` our own fault. After `missing` and `limit` no build is complete.
- The report of the `App` keeps every error, because a design may catch one and go on (`app.report()`).
- A feature that Fusion would keep in a bad state raises nothing: its `health_state` and message say it.
- **Where nobody has looked up what Fusion does, the build says so**: `Report::assumed` has a sentence for each rule of ours that it relied on.

## How a feature changes bodies

`outline.rs` turns profiles and faces into borders, the crate [`feature`](../../kernel/feature) makes solids of them (the tools), and `apply.rs` brings the tools together with the bodies: new body, join, cut or intersection, which bodies take part, what they are called afterwards, and the health of the feature. It works everything out first and changes the design last, so an error leaves the design as it was. Every feature with an `operation` goes through `apply`.

## Looks and materials

`App::new(kernel).with_library(library)` gives a design the library of the crate [`material`](../material). All of Fusion's libraries hold the same entries here, found by their `fusionNames` and after those by their `searchWords`. A name that no entry has is an error, never a grey default. `palette.rs` keeps the names, `property.rs` translates the properties, `wear.rs` is what parts wear.

- A look that a design makes with `addByCopy` is one of `app.scene_looks()` and no entry of the library.
- A look lists only the properties that our looks can keep. Fusion lists about 30.
- A design reads only what the design has set, never what its user has chosen on top.

## Files, fonts and pictures

A design names files by their Windows paths, and this crate never opens one itself: the program passes the `Files` that its designs may reach (`App::open_files`). Without them every import and every export is an error of the kind `limit`.

- An imported STEP file becomes one new component, named after the file, with one body for each solid.
- `ExportManager.execute` writes STEP, STL and 3MF. The same design gives the same bytes. 3MF is in millimetres, and so is STL until the design sets `unitType`. The triangles lie within 0.002 mm of the shape. Fusion's own archive is a closed format, and asking for it is an error.
- `App::written` gives everything that is seen in a document as STEP, STL, 3MF and GLB, for a program that builds designs.
- `App::with_fonts(folders)` says where the fonts are. Without folders, and for a font that is in none of them, adding a text is an error.
- `App::with_letters_of(LettersOf::August2026)` draws letters with cubic curves in the place of the parabolas of their font, as in Fusion's files of that month. It is there for comparing with such files, off by default, and named in the report.
- `App::with_unit_of_new_documents(unit)` is the unit of the documents that a design opens, as in Fusion's preferences; millimetres without it. The report names each place where a design relied on it.
- `App::know_logged` tells what a log of Fusion says about single roundings, where our kernel has no answer of its own. The report names each one that was used.
- `Viewport.saveAsImageFile` draws the bodies that are seen, with their looks, through the crate [`picture`](../picture).
- `sendToPrintUtility` is kept, and nothing is ever sent.

## What is missing

Each of these says so when a design asks for it:

- fillets with a changing radius, sweeps along edges, lofts with sections of several areas, a tapered sweep of anything but one circle;
- projections into a sketch, open profiles from edges;
- a joint with a motion that is made as built;
- DXF files, STL files as text, saving a document;
- texts that are underlined, or along a path that is no line, circle or arc of the same sketch;
- planes, axes and sketches made for an occurrence, and a thing of one document in a function of another;
- bodies made by hand of several shells, or with weights in their splines;
- changing a parameter after something was built with it.

## What is not certain

Most rules rest on Fusion's published definitions, on files that it wrote and on answers that it gave. Where there was nothing to look at, this is what we do:

- After a join the first body keeps its name and its references. A join of bodies that do not touch leaves them apart, as pieces of the target.
- The new bodies of one extrusion are numbered by a rule that was read off a few files (`body_order.rs`). Areas of different sizes are numbered from large to small.
- `Feature.faces` has every face that lies on the tools of the feature with a part of its area.
- On a face, on a plane at an angle and on one through three points the axes of a sketch follow the rule `upright` in [`sketch`](../../kernel/sketch), and the areas of a sketch are numbered in the order that is described at `areas` there.
- A cut that names no bodies takes every visible body in its way, in every component.
- When a cut leaves several pieces, the largest keeps the name and all references, and the others follow from large to small. Fusion has another order, whose rule nobody knows.
- A body that is deleted takes along the step that made it, when that step did nothing else and nothing has changed the body since. Logs of Fusion count the steps so. In all other cases only the body goes.
- Lofts along rails, closed ones, and those between outlines with different numbers of curves are not compared with Fusion. For rails it is known that our rule is another one.
- Of the curves through points of a sketch, those through fewer than 32 points, those in space and those with a tangent at an end are assumed.
- "Through all" ends 10 mm behind the farthest corner of the component's bodies. How long Fusion makes a new body nobody has looked at.
- A bevel that needs more of a flat face than there is between two of its borders is refused, as in Fusion's files (`bevel_rule.rs`). A step that rounds an outer edge of a flat face and an inner edge on another border of it is refused when the first rounding reaches the inner edge; this one rests on one log.
- The token of an edge finds, after a change, what still runs in the same place and direction. The token of a face is an error of the kind `missing` once its body has changed.
- The numbers of `tempId` are ours. The angles of an `Arc3D` are measured from its reference vector; which one Fusion chooses nobody has looked up.

## How to add a function

1. Find what is open: `grep -rn 'missing("' src`.
2. Replace `Err(self.missing("Sketch.project", "sketch"))` by the work, and take the `_` off the parameters. The row in the table is there already.
3. A new name needs a row, a function, and for a new class a line in `table::CLASSES` and in `lib.rs`. All parameters appear. One that may be left out ends with `?` in the row and has its default there: `a.or(2, true)?`.
4. Say what the function does that nobody has compared, with `Report::assume`.

`tests/habits` holds one of Fusion's habits in each test. `tests/names.rs` finds properties that are misspelt, and notes that nobody reads.
