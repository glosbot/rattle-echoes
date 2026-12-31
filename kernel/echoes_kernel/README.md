# echoes_kernel: the kernel in one crate

This is the crate that a program of yours needs. It holds no code of its own: it hands on what the fourteen crates behind it can
do, sorted by what one wants to do.

```rust
use echoes_kernel::{Frame, Shapes, Vec3, solid};

let mut shapes = Shapes::default();
let plate = solid::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(40.0, 30.0, 4.0))?;
```

| | |
|---|---|
| at the root | bodies, joined, cut and measured: `Body`, `Shapes`, `join`, `cut`, `topology`, `measure`; points, frames, errors |
| `sketch`, `area`, `curve`, `surface` | drawings and letters, flat areas, curves in space, surfaces |
| `form` | sculpted bodies: a cage of points and faces, and its smooth surface as an exact body |
| `solid`, `spring`, `hole`, `thread`, `relief` | making solids |
| `deform` | changing the shape of a whole body, and pressing outlines and reliefs onto any face |
| `edge`, `face`, `split`, `pattern`, `plastic`, `mould` | changing them |
| `helpers` | planes, axes, points and places that only help, the best plane, the middle line of a pipe |
| `measures`, `view`, `origin` | asking about them |
| `lattice` | bodies from a function in space: gyroids, bars that repeat, solids filled with them |
| `drawing` | technical drawings: views with hidden lines, sections, dimensions, sheets; SVG, PDF, DXF |
| `file` | STEP, STL, 3MF, GLB, DXF, fonts |

Each function is explained where it is written: `cargo doc --open -p echoes_kernel`.

**What may change.** Build on this crate alone. The crates behind it may change from one version to the next without a word.
Until version 1.0 this one may change too, and [the list of changes](../CHANGELOG.md) then says so. A new version may add kinds of
curves, surfaces and faults: end a `match` over them with `_`.

## Examples

`cargo run --example NAME`; [a test](tests/examples.rs) compares each with numbers worked out by hand.

| | |
|---|---|
| `bracket` | an angle bracket with four holes, as a STEP file |
| `plate` | a drawing with holes, pushed upwards |
| `cup`, `rail` | turned around an axis; between two circles along an arc |
| `edges`, `flange` | roundings and bevels, a ring of holes |
| `holes` | a row of holes |
| `letters`, `word` | letters as solids, drawn by hand or from a font of yours |
| `constraints` | a loose drawing, put right by rules |
| `sections` | a cut, a shadow and a thrown curve |
| `moon` | flat areas between circles |
