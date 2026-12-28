# Build a part

An angle bracket with four holes, from an empty folder to a STEP file that other design programs open.

<img src="pictures/bracket.png" width="600" alt="Two plates at a right angle, with two holes in each and a rounding in the inner corner">

Just looking? The same program is in this repository: `cd kernel`, then `cargo run --example bracket`.

## 1. A project

With [rustup](https://rustup.rs): `cargo new bracket`, then two files in that folder.

`Cargo.toml`:

```toml
[package]
name = "bracket"
version = "0.1.0"
edition = "2024"

[dependencies]
echoes_kernel = { git = "https://github.com/glosbot/rattle-echoes", tag = "v0.1.0" }

[profile.dev]
opt-level = 1       # without it the kernel is slow
```

`rust-toolchain.toml`, the compiler that the kernel is tested with:

```toml
[toolchain]
channel = "nightly-2026-08-15"
```

## 2. The program

`src/main.rs`. As it stands on this page it is under the [MIT licence](../LICENSE.md#mit-license): copy it and make it your own. The kernel that it calls keeps its licence.

```rust
//! An angle bracket with four holes, as a STEP file: `cargo run --example bracket` writes bracket.step.

use echoes_kernel::{
    Body, Error, Frame, Shapes, Vec3,
    edge::{Radius, Rounding, fillet},
    file::{self, Item, Part, Scene, step::Header},
    solid::{End, cone, cuboid},
    topology,
};

/// How thick both plates are, in millimetres.
pub const THICK: f64 = 4.0;

/// A foot that lies on the plane z = 0, and a wall that stands on one end of it.
pub fn bracket(shapes: &mut Shapes) -> echoes_kernel::Result<Body> {
    // Two plates, each given by its middle and its three sides, become one body.
    let at = |x, y, z| Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD };
    let foot = cuboid(shapes, &at(20.0, 0.0, THICK / 2.0), Vec3::new(40.0, 30.0, THICK))?;
    let wall = cuboid(shapes, &at(THICK / 2.0, 0.0, 20.0), Vec3::new(THICK, 30.0, 40.0))?;
    let solid = echoes_kernel::join(shapes, &[&foot, &wall])?;

    // Two holes in each plate: round bars that reach out on both sides, cut away together.
    let end = |x, y, z| End { centre: Vec3::new(x, y, z), radius: 2.5 };
    let mut bars = Vec::new();
    for y in [-8.0, 8.0] {
        bars.push(cone(shapes, end(28.0, y, -1.0), end(28.0, y, THICK + 1.0))?);
        bars.push(cone(shapes, end(-1.0, y, 28.0), end(THICK + 1.0, y, 28.0))?);
    }
    let solid = echoes_kernel::cut(shapes, &solid, &bars.iter().collect::<Vec<_>>())?;

    // The inner corner gets a rounding. An edge is found by where it lies.
    let faces = topology(shapes, &solid)?;
    let inside = |p: Vec3| (p.x - THICK).abs() < 1e-6 && (p.z - THICK).abs() < 1e-6;
    let corner = faces.edges.iter().position(|edge| inside(edge.curve.start_point()) && inside(edge.curve.end_point()));
    let corner = corner.ok_or(Error::broken("the bracket has no inner corner"))?;
    let rounding = Rounding { edges: vec![corner as u32], radius: Radius::Constant(3.0), smooth: false };
    fillet(shapes, &solid, &faces, &[rounding], false)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut shapes = Shapes::default();
    let bracket = bracket(&mut shapes)?;
    println!(
        "{} faces, {:.3} mm³",
        topology(&shapes, &bracket)?.faces.len(),
        echoes_kernel::measure(&shapes, &bracket)?.volume
    );

    let scene = Scene {
        name: "bracket",
        program: "example",
        shapes: &shapes,
        looks: vec![],
        parts: vec![Part { name: "bracket", body: &bracket, look: None, faces: vec![] }],
        items: vec![Item { name: "bracket", part: 0, place: None }],
    };
    let made = file::step::model(&scene)?;
    std::fs::write("bracket.step", file::step::write(&made.model, &Header::default())?)?;
    Ok(())
}
```

## 3. What it says

`cargo run` writes `bracket.step` and prints:

```
13 faces, 8863.783 mm³
```

The same by hand: two plates of 9120 mm³, less four holes of together 314.159 mm³, and 57.942 mm³ more in the rounded corner.

## What to know

- **Millimetres and radians**, everywhere.
- **`Shapes`** holds the exact surfaces of all bodies. Every step gets it and may add to it.
- **A step gives a new body.** The old one stays as it was, so you can go back to it.
- **Ask for the edges again after each step**, with `topology`, and find them by where they are. Their numbers change.
- **What cannot be done is an error.** A wrong body without one is a bug. With a rounding of 50 mm in place of 3 the program ends with:

  ```
  Error: Error { fault: Refused, text: "a bevel or rounding that takes 50.0000 and 50.0000 mm of the faces beside edge 19 is larger than one of them", case: None }
  ```

## Next

| | |
| --- | --- |
| a drawing with holes, pushed upwards | [plate.rs](../kernel/echoes_kernel/examples/plate.rs) |
| a body turned from its cross-section | [cup.rs](../kernel/echoes_kernel/examples/cup.rs) |
| a ring of holes, roundings and bevels | [flange.rs](../kernel/echoes_kernel/examples/flange.rs) |
| settings, named bodies, several files at once | [Make your own design](your-own-design.md) |
| what is where in the crate | [the README of `echoes_kernel`](../kernel/echoes_kernel/README.md) |
| all steps, and what they cannot do yet | [the README of `feature`](../kernel/feature/README.md) |
| what each function takes and gives | `cargo doc --workspace --no-deps --open` in `kernel` |
| can you trust the numbers? | [How a result is checked](checking.md) |
