# echoes: whole designs

The one crate that a design of yours needs. It has everything of [`cad`](../cad/README.md), with which a design is written, and
`make`, which builds one and gives its files.

```rust
let made = echoes::make(&BOX, &[("width", 80.0.json())])?;
for file in made.save(".")? {
    println!("{}", file.display());
}
```

| | |
|---|---|
| `src/lib.rs` | what the crate offers, all of it from others but this |
| `src/made.rs` | `make` and `Made`: the bodies, the files, what a reader has to know |
| `examples/test_box.rs` | a whole design: a box with three settings |

`echoes::kernel` is the kernel under it, for a design that needs a curve or a number of its own.

The crates behind this one, `cad`, `fusion`, `design` and `material`, are its inside. They may change without a word.

    cargo run -p echoes --example test_box    builds the box and writes its files
