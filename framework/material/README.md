# material: what parts are made of and how they look

A library of materials with physical values and of looks for the screen, the user's own entries beside it, the rules for which look counts on a part, and what the parts weigh.

A number that nobody can prove is worse than none. So every physical value carries its unit, how sure it is and where it was read, and a value without a source stays unknown. What would be worked out from an unknown value is unknown too: a lamp with one part of unknown density has no mass, and the answer names the part and the reason.

```rust
let library = Library::plain()?;                  // or Library::open(folder, ..) with files of your own
let petg = library.materials.find("petg")?;
let density = petg.get(Property::Density);        // value, status, source, note
let foot = mass(Some(90_000.0), Some(petg));      // cubic millimetres in, grams out, or the reason why not

let assigned = Assigned::new(&user, &model, &parts);
let shown = assigned.look(&library, "foot", None)?;   // the look, where it was set, and by whom
```

[`examples/weigh.rs`](examples/weigh.rs) weighs a lamp of three parts. `cargo run -p material --example weigh` starts it.

Lengths are in millimetres, volumes in cubic millimetres, masses in grams.

## The library that comes with it

`Library::plain()` reads the two files in [`library`](library), which are built in: plain looks in neutral colours, chosen by eye, and a few usual materials, whose values were read on public pages. Each value names its page. It is small on purpose: enough to show a part and to weigh it. A folder of files in the same form takes its place, and `tests/rules.rs` names the limits of every field.

A design that was written for another program asks for looks and materials by the names they have there. An entry lists such names in `fusionNames`, those that a design gives to its own copies in `designNames` (a `*` at the end stands for any rest), and words that designs search for in `searchWords`.

## What is where

| File | Holds |
| --- | --- |
| `entry.rs` | what materials and looks have in common: a value with its status and source, names, rules |
| `material.rs` | a material and its properties, each with the one unit that is accepted |
| `look.rs`, `surface.rs` | a look; the layers, fibres, threads, strokes and plies on it |
| `stated.rs` | the difference between "it has none" and "nobody has said" |
| `library.rs`, `shelf.rs` | the lists of the library with the user's own entries and favourites; reading, export, import |
| `assign.rs`, `assigned.rs` | what is set on components, places, bodies and faces, and which of it counts |
| `scene_look.rs` | a look as one design has it: an entry of the library, or one that the design has made |
| `scene_material.rs` | a material that a design has made, with its own values |
| `mass.rs` | the mass of a body, and of several with their centre |
| `store.rs`, `change.rs`, `stock.rs` | the user's files, and the answers of a web service that reads and changes them |
| `fields.rs`, `layout.rs`, `old.rs` | reading an object field by field, how the files are laid out, the former form of the user's list |
| `error.rs` | what went wrong |

## Rules

- **A value has a source or it is unknown.** The status says how sure it is: `documented`, `measured`, `owner`, `derived`, `provisional`, `unknown`.
- **One unit for each property.** A value in another unit is refused, never converted.
- **What is wrong is said all at once.** A file with five faults gives five sentences, and nothing of it is taken.
- **The library cannot be changed.** Duplicate an entry to change it. When a new library brings an id that the user has already, both stay, and the user's is found first.
- **What the user sets goes before what the model sets.** Within each, the first that is set counts: face, body, place, component, look of the material.
- **An id that is gone is an error.** Nothing stands in for it.
- **An edit gives a new list** of assignments and leaves the old one as it is, so undo only has to bring that back.
- **What the user has in stock stays with the user.** No export and no archive has it, and an error names an item by its id only.

## Limits

- A look holds numbers for a renderer. The crate draws nothing.
- Only one `Store` may be open for a folder at a time: files are replaced in one step, but nothing locks them.
- A material is the same in all directions. The stiffness of wood along the grain, or of a print across its layers, has no place yet.
- A property has one value. How it changes with the temperature can only stand in the note.
- The mass is that of a full body. The infill of a print is not known here.
- A face is found again by a point on it and the kind of its surface. Where to look is up to the program that has built the shape.

## Tests

| File | Checks |
| --- | --- |
| `tests/rules.rs` | the limits of every field: what breaks a rule is refused, with a sentence that says what is wrong |
| `tests/built_in.rs` | the files in `library` |
| `tests/use.rs`, `tests/service.rs` | finding, copying, changing, export and import, by calls and by requests |
| `tests/assign.rs`, `tests/scene_look.rs`, `tests/scene_material.rs` | which look counts, masses, and looks and materials that a design makes |

Expected values are written down by hand. The small library in `tests/common` and all stock are made up.
