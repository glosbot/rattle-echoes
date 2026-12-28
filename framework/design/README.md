# design: one design as a tree with a history

A `Session` is one open design: components that stand in each other, bodies, sketches, construction planes, axes and points, parameters, joints, looks, attributes, pictures to draw over, views with a name, and the history of how it was made. It computes no shapes itself. That is done by the crates of the [kernel](../../kernel) below it, through the trait `Kernel`, which a test can exchange.

Lengths are in millimetres, angles in radians. Coordinates are those of the component that a thing belongs to.

```rust
let mut session = Session::new(Rc::new(Rattle));
let place = Matrix::IDENTITY;
let occurrence = session.add_new_component(session.root(), place)?;
let lid = session.occurrence(occurrence)?.component;
session.rename(Thing::Component(lid), "Lid")?;
```

[`examples/hinged_box.rs`](examples/hinged_box.rs) makes a box with a lid that opens. `cargo run --example hinged_box` starts it.

## What is where

| File | Holds |
| --- | --- |
| `session.rs` | the session; adding components, bodies, sketches and construction things |
| `node.rs` | what is kept for each thing, and finding it by its id |
| `thing.rs` | what all things have in common: token, owner, name, attributes (faces have them too), deleting |
| `occurrence.rs` | where components stand in each other; paths, matrices, copies of bodies |
| `history.rs` | steps, groups, undo |
| `marker.rs` | going back and forward in the history, deleting what comes later |
| `formula.rs`, `parameter.rs` | units, formulas, named numbers |
| `rule.rs` | constraints and dimensions of sketches, and solving a sketch when they change; rounding a corner, deleting a curve |
| `look.rs` | looks, materials, opacities, and which of them is seen |
| `joint.rs`, `joint/`, `joint_list.rs` | joints, the poses they allow, and the joints of a design |
| `canvas.rs` | pictures on planes |
| `view.rs` | the window with its camera, and views with a name |
| `construction.rs` | planes and axes made from other things |
| `kernel.rs` | the functions that compute shapes, as a trait |
| `report.rs` | what went wrong during a build |
| `doubt.rs` | whether a build relies on the axes of a sketch or on the order of its areas where they are only assumed |

## Rules

- **An id is never given twice.** What was deleted stays in its list, marked. An old id is then recognised: the answer is the error "the body is no longer valid", never another body.
- **A face, an edge or an area belongs to one version** of its body or sketch. When that changes, they are others.
- **A path says which place is meant** when a component stands in several: the occurrences from the root, or from another component, down to it.
- **The kind of document is left open** until a caller sets it with `Session::set_intent`. An open design takes components; a part refuses the second one.
- **Changes of bodies belong to the step that is open.** `Session::step` writes a step into the history, lets a function do the work, and takes everything back when that fails.
- **The marker says how much of the history is done.** `Session::move_marker` goes back and forward, and what is made then goes in between. What comes after the marker is not there until the marker passes it again; `Session::delete_after_marker` deletes it for good. Going back to 0 and deleting the rest empties a design, except for bodies that no step has made.
- **A step can be suppressed.** `Session::suppress` takes back what it did, or does it again. It keeps its place in the history, and the marker passes it without doing anything.
- **A move by hand is not in the history until a snapshot keeps it.** `Session::add_snapshot` does that. The next step puts back what no snapshot keeps, and the report names it. A direct design needs none.
- **A direct design has no history.** `Session::set_parametric` throws it away; what was made stays. A step still works there, but it is gone as soon as it is done.
- **A later step protects an earlier one.** A step can be undone as long as no later one has changed the same bodies.
- **What the user sets goes before what the program sets**, for looks and materials. Both are kept.
- **A temporary body stands nowhere.** It has no name, no component and no place in the history, and no step can use it. `Session::add_body` with its shape makes a lasting one.
- **A sketch follows its dimensions, and they follow the parameters in their formulas.** What cannot hold is refused, and nothing moves.
- **A sketch begins with its origin**, the point `SketchNode::ORIGIN`. It never moves and cannot be deleted.
- **A deleted curve takes its rules with it**: the points that hang on nothing else, and the constraints, dimensions and parameters of all of them.
- **Joints decide where occurrences stand.** A joint that contradicts the others is refused, and nothing moves.

## Limits

- Steps cannot be worked out again: a changed parameter does not change a body that was built with it, and the marker cannot pass a step when one of its bodies was changed before it. For the same reason a step cannot be suppressed when its bodies were changed after it.
- Looks on single faces are lost when the body gets another shape. They stay when it only moves, with `Session::move_body`.
- So are attributes on faces, and `Session::faces_followed` tells it. A caller has to refuse "nothing is written on this face" then: in Fusion the faces keep them, and every piece of a face that was split has them.
- There is no window. The camera, the style and the size hold what was set and nothing else: where the camera stands after "show everything", only a window could say; the box that is to be seen is kept with it.
- A picture is not opened, so its size on the plane is not known before it is set.
- A joint cannot hold an occurrence while another one holds something inside it.
- Where the behaviour of Fusion is not known, the comments of the functions say what was chosen.
