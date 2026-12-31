# history: designs as a list of steps

Keeps the steps of a design with their settings, builds again only what a change touches, and says which face became which. Uses `num`, `geom`, `area2d`, `body`, `sketch`, `feature` and `io`.

Lengths in millimetres, angles in radians; in formulas every number can have its unit.

- **A design** (`Design`): parameters, steps, groups and a table of variants. Nothing in it is built.
- **Formulas** (`evaluate`): `+ - * / % ^`, comparisons, `and or not`, `if(a, b, c)`, some twenty functions, units of length and angle. A formula names a parameter, `Step.setting` of any step, or `Step.value` of a value that an earlier step gives. A length added to an angle, a circle of names and a division by 0 are refused.
- **Building** (`Workshop`, `Built`): what a step gives depends on its kind, its settings and the bodies that it asks for, and on nothing else. All this has a checksum; what was there before is taken from the store. So a design after many changes has the same bytes as one that is built anew.
- **A step that fails** says why, and what it should have made or changed is missing for all later steps, with the name of the step where it began. Nobody gets the body from before in its place.
- **Names that last** (`FaceRef`, `EdgeRef`): a face is called after the step and the role in which it was made: `#1.top`, `#3.on(#1.end|#1.side 2)` for the rounding on an edge, `#4:2(..)` for the second copy. An edge is known by its two faces. Pieces of one face are told apart by their neighbours, or by their place among as many as there were. What is gone, or cannot be told apart, is an error that names it and the step that took it away.
- **What a step did** (`Changes`): for faces and for edges, by number, which came through whole, which are changed and into what, which are lost and which are new; and for each rounding or bevel the edge in whose place it stands. `changes` compares any bodies the same way.
- **Working on it** (`Document`): `edit` with `undo` and `redo`; move, switch off, insert and take out steps; `roll_to` ends the design earlier for now; groups; variants; `only_if` switches a step by a formula. `move_step`, `remove` and `edit_safely` refuse a change that breaks a step which was built before.
- **A file** (`write`, `read`): a zip with a readable list of steps, whose content has a checksum. The same design always gives the same bytes.
- **A step of one's own** (`custom`): `Operation::new` with its settings (kind, unit, limits, default) and a function. It is built, moved, switched, stored and read like all others. Without its function a stored step says so by name and keeps its settings, and with `custom::kept` its last body, marked as old.
- **Parts of another design** (`linked`): bodies, sketches and values out of a stored design, in one version with one checksum. A newer version is reported and never taken by itself; `Document::update` takes it, `unlink` keeps the bodies. A missing or another file is an error with its path while the last body stays, marked as old. A design that needs itself is refused with the whole chain.
- **Bodies from outside** (`Document::give`): a body that a program or a file brought becomes a step.

## The steps that are there

| Kind | Steps |
| --- | --- |
| Sketches | `rectangle`, `circle`, `outline` (corners with radii), each on a plane or a flat face, with holes |
| Solids | `block`, `cylinder` (also a cone), `ball`, `extrude`, `revolve` |
| Bodies | `join`, `cut`, `common`, `move`, `split`, `remove`, `row`, `circle of copies`, `mirror` |
| Edges and faces | `fillet`, `chamfer`, `shell`, `offset face`, `remove face`, `draft`, `hole` |
| Values | `measure`, `value` |
| From elsewhere | `linked`, `given`, and any `Operation` of the caller |

```rust
use history::{Design, Document, Library, NewStep, Workshop};

let mut design = Design::new("Plate");
design.parameter("holes", "4", "Number of holes")?;
design.add(NewStep::new("block", "Plate").with("name", "Plate").with("width", 80.0).with("depth", 40.0).with("height", "5 mm"))?;
let drill = NewStep::new("cylinder", "Drill").with("name", "Drill").with("diameter", 6.0).with("height", 7.0);
design.add(drill.with("x", 10.0).with("y", 20.0).with("z", -1.0))?;
design.add(NewStep::new("row", "Drills").with("body", "Drill").with("count", "holes").with("x", "60 mm / (holes - 1)"))?;
let cut = design.add(NewStep::new("cut", "Holes").with("body", "Plate").with("tools", "Drill"))?;

let mut document = Document::new(design, Workshop::new(Library::standard()));
document.edit("More holes", |design| design.set_parameter("holes", "6"))?;
document.built().check()?;
// The six bars left their walls in the plate and lost both ends
assert_eq!(document.built().changes(cut)?.faces.lost.len(), 12);
```

## What it cannot do

- Loft, sweep, pipes, threads, sheet metal, sculpted bodies and lattices are not among the steps that are there. `Operation` takes them in with a few lines, because a function may call the whole kernel.
- A sketch is made of rows of corners, not of constraints; a step of one's own can solve a `sketch::Sketch` and hand the outline on with `Work::draw`.
- Steps are built one after the other, not on several cores at once.
- A side of an outline belongs to the corner where it begins. A new corner in the middle of a side makes a new side: what was chosen at its far end is gone, and is named.
- A face with a very long history has a name that is cut to a checksum; it still lasts, but a person cannot read it.
- A link takes a whole file from a place that the caller gives (`Files`); there is no search for files and no merging of two versions.
