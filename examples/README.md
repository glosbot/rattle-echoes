# examples: what each operation does, as real parts

Each operation that is done here has three or more designs that show it at work: a hole step makes a hydraulic manifold, a bolted gearbox cover and a spray pipe. The program `make` draws them and writes them as STEP files. People and AI agents read [CATALOG.md](CATALOG.md) to find the operation they need, and then the source of the nearest design to see how it is called.

```
src/GROUP/OPERATION/KEY.rs    one design
src/GROUP/OPERATION/mod.rs    what the operation does, and the list of its designs
src/GROUP/mod.rs, src/list.rs the catalog: each operation, what it can do and what is missing
src/draw.rs                   outlines, blocks, rods, wires and arrows that many designs need
CATALOG.md                    all of it as a page to read; written by examples/catalog.rs
made/OPERATION.txt            the sizes of every part, and what OpenCascade measured in its STEP file
```

Operations that nobody has written yet stand in the catalog with `built: &[]`, so that one sees what is missing.

## Make and check them

```
cargo run --release -p examples --example make FOLDER hole     # makes all of `hole`, with every setting at both ends
python3 examples/judge.py FOLDER                               # OpenCascade reads the STEP files, measures them again and fills every face with triangles
python3 examples/keep.py FOLDER                                # writes made/OPERATION.txt from both
python3 examples/limits.py FOLDER/limits.jsonl FOLDER          # measures the STEP files against the limits of the car industry
cargo run --release -p examples --example catalog examples     # writes CATALOG.md again
cargo test --release -p examples                               # the rules below; with `-- --ignored every_design` behind it also that all sizes are still the same
```

`FOLDER` gets a picture and a STEP file of each design and `list.txt`. How to get OpenCascade for `judge.py`: [the judges of the kernel](../kernel/cases/judges/README.md).

## How a design is written

Start from [`src/solids/hole/manifold.rs`](src/solids/hole/manifold.rs).

- **A real part.** Something that a person knows and that needs the operation: a manifold, not a block with a hole. Three designs of one operation are three different things, and together they show as many of its variants as they can.
- **The operation in the leading role.** Take it away and nothing is left of the idea. Other operations only prepare the part.
- **One sees what it does.** What was there before goes to `Stage::before`, what the operation works with to `Stage::tool`; both can be switched on. What lies inside is shown by a copy cut open beside the part, or by parts that float apart. Curves and points become thin wires and dots with `draw::wires` and `draw::dots`.
- **Steps that tell the story.** Each `Stage::step` has a short name and one sentence with the sizes and the reason.
- **Two to five settings** that change the operation itself. Every value between the limits gives a sound design; `make` tries both ends of each.
- **Numbers that prove it.** `Stage::note` writes down what was measured. Where a formula or a second way gives the same number, `Stage::proof` compares the two.
- **Only what the kernel does.** When it refuses something or gets it wrong, the design does not hide it: choose other sizes and write the fault down in `made/faults/OPERATION.md`, with the smallest input that shows it.
- **Short.** One file below 200 lines, without helpers that `draw` has already. The names say what things are; comments say why. No brand names, no names of people or projects.
