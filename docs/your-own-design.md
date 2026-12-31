# Make your own design

In Coded Agentic Design a part is a program: settings go in, bodies come out. This one is a box with three settings, from an empty folder to files for a slicer or another design program.

Just looking? The same program is in this repository: `cargo run --example test_box`.

## 1. A project

With [rustup](https://rustup.rs): `cargo new test_box`, then two files in that folder.

`Cargo.toml`:

```toml
[package]
name = "test_box"
version = "0.1.0"
edition = "2024"

[dependencies]
echoes = { git = "https://github.com/glosbot/rattle-echoes", tag = "v0.2.0" }

[profile.dev]
opt-level = 1       # without it the kernel is slow
```

`rust-toolchain.toml`, the compiler that everything is tested with:

```toml
[toolchain]
channel = "nightly-2026-08-15"
```

## 2. The design

`src/main.rs`. Everything down to `BOX` is the design:

```rust
//! A whole design, a box with three settings: `cargo run --example test_box` builds it and writes its files.
//!
//! Everything down to `BOX` is the design, as it would stand in a crate for designs. Below it is what a program does.

use echoes::shared::{Extrude, Sketcher};
use echoes::*;

parameters! {
    /// The box, in millimetres.
    pub struct Size: "size", "Size", enabled true;

    /// Along x.
    width: float = 40.0, "Width / mm", 10.0..=200.0, step 0.5;
    /// Along y.
    depth: float = 30.0, "Depth / mm", 10.0..=200.0, step 0.5;
    /// Upward from the plane z = 0.
    height: float = 20.0, "Height / mm", 5.0..=100.0, step 0.5;
}

fn schema() -> Schema {
    Schema { name: "Test box".to_string(), parts: vec![Size::part()], more: Vec::new() }
}

fn build(root: &Component, settings: &Settings, _outside: &dyn Outside) -> Result<()> {
    let size = Size::read(settings)?;
    let sketch = Sketcher::new(root)?.on_xy("Outline", 0.0)?;
    sketch.rectangle_center_mm(0.0, 0.0, size.width, size.depth)?;
    let outline = sketch.profile(0)?.ok_or_else(|| Stop::runtime("the outline encloses nothing"))?;
    root.extrude_mm(&outline, size.height, Extrude::body("Box"))?.bodies()?.item(0)?.set_name("Box")
}

/// What a crate for designs puts into its list.
pub const BOX: Model = Model { id: "test_box", schema: Some(schema), build };

fn main() -> Result<()> {
    // Settings that are not named here keep their defaults.
    let made = make(&BOX, &[("width", 60.0.json())])?;
    let body = made.root.b_rep_bodies()?.item(0)?;
    println!("{}: {:.3} cm³, {} faces", body.name()?, body.volume()?, body.faces()?.count()?);
    for file in made.save(".")? {
        println!("{}", file.display());
    }
    Ok(())
}
```

## 3. What it says

`cargo run` writes the files and prints this, on Windows with `.\` for `./`:

```
Box: 36.000 cm³, 6 faces
./test_box.step
./test_box.stl
./test_box.3mf
./test_box.glb
```

By hand: 60 x 30 x 20 mm are 36 cm³.

## What to know

- **`parameters!` is the only list of the settings.** Defaults, ranges and steps stand there once. A program can show them, as `maker describe` does.
- **Lengths are in centimetres and angles in radians**, unless a name ends with `_mm`. The calls have the names and the order of Autodesk Fusion's interface, in Rust's spelling, and that program counts so.
- **What cannot be done ends the build** with its reason. `made.report()` has what was refused or assumed on the way.
- **The time and files beside the design** come through `Outside`, so that a build gives the same bodies tomorrow.

## Next

| | |
| --- | --- |
| two bodies, a table of settings, tests with numbers by hand | [hello_box](designs/hello_box.md) |
| helpers for sketches, edges, parts and components | [the README of `cad`](../framework/cad/README.md) |
| your design in the program with the commands `list`, `describe` and `build` | [the README of `maker`](../framework/maker/README.md#another-design) |
| only a kernel, without settings and names | [Build a part](first-part.md) |
