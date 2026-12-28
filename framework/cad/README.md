# cad: what designs are written with

CAD is Coded Agentic Design: a person says what a part has to be, an agent writes it as a program, and both can read and
check it. Such a design is a function that makes typed calls: it draws sketches, extrudes them, rounds edges. This crate has
these calls, the parameters from which the panel of a design comes, and helpers. It knows no design. A design outside of this
repository names only [`echoes`](../echoes/README.md), which hands on everything here and can build it too.

    root component + settings  ->  a design  ->  typed calls (cad)  ->  Host  ->  the document (fusion), or what a test brings

## What is here

| | |
|---|---|
| `src/calls/` | Fusion's classes as typed calls: `sketch.set_name("Lid")?`. All of them stand at the root too: `cad::Sketch` |
| `src/shared/` | helpers by subject: `Build`, `Sketcher`, `Extrude`, `Edges`, `Part`, `Rules` |
| `src/parameters.rs`, `schema.rs`, `settings.rs` | one table, `parameters!`, from which come the typed parameters and the panel |
| `src/model.rs` | `Model`, a design with its name |
| `src/outside.rs`, `json.rs` | the files beside a design, and the time |
| `src/stop.rs`, `place.rs`, `python.rs` | errors with Python's names, the line where they happened, numbers as Python writes them |
| `tests/names.rs` | every name of Fusion that is declared here against the tables of `fusion` |

Lengths are in centimetres and angles in radians, as in Fusion. `mm(2.5)` turns millimetres into centimetres, and helpers
whose names end with `_mm` take millimetres.

### Why a layer of its own over `fusion`

The typed functions of `fusion` go straight to our kernel: nobody could look on, and a design could not be checked before
the kernel can do everything. By name (`fusion::table`) every call can be seen, but a wrong name shows only when it runs.
`cad` has both. Each function has Fusion's name in Rust's spelling and Fusion's parameters, and all end in one trait
`Host`. The program answers with `App`, a test with whatever it likes. Each call also knows its line in the design; helpers
have `#[track_caller]`, so that the line is the one in the design and not the one in the helper.

## A crate with designs

1. `Cargo.toml` names `cad`, and also `num` when the design calculates with sines or points (`num::functions`).
2. A design is a `Model`: its name, its schema and its build function. The [example of `echoes`](../echoes/examples/test_box.rs) shows all three. `Build` and
   `Part` add a component and a closed group in the history for each part.
3. A program takes it in: [`maker`](../maker/README.md#another-design) is one.

A name of Fusion that is missing here is added to its class in `src/calls/`, with the rows of `classes!`: `read` for a
property, `set` for giving it a value, `call` for a function, `make` for one of the class itself, `each` for walking
through a list. It cannot be done in another crate, as Rust adds functions to a type only where the type is made. When
`fusion` lacks the function too, it is written there first; `tests/names.rs` compares the two.

## Commands

    cargo test -p cad                      names, helpers, numbers as Python writes them
