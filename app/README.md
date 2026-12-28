# The page

The designs in 3D, in your browser: choose values, build, look at the parts, take the files.

```
python3 tools/rattle.py run app      # with the Rattle compiler that is here
cargo run --release -p app           # or with Rust
```

Then open <http://127.0.0.1:4180>. `--port`, `--out` and `--fonts` are the options. For the first time: [docs/start.md](../docs/start.md).

- One program without anything else: no Node, no packages, no network. The page is inside of it; only the pictures of the examples are read from `page/`.
- It answers this computer only, builds one design at a time and overwrites the files of its last build, in `out/app/DESIGN/`.
- A design that you add to [`maker`](../framework/maker/README.md) appears here by itself, under *Designs*.
- Under *Examples* stand whole things with nothing to choose: [a house](../docs/designs/house.md) of 5,962 parts and [an electric SUV](../docs/designs/electric_suv.md) of 3,388. The house takes about three minutes to build, the car about twenty. Then a slider goes through the stages of the work, from the footing to the shrubs, or from the battery to the lamps. What was built is still there when you start the program again. [Step 8 here](../.agent/skills/04_film_a_design.md) adds one of yours.

| | |
| --- | --- |
| `src/serve.rs` | just enough HTTP, and who is refused |
| `src/answer.rs` | what each address gives |
| `src/work.rs` | the builds, made by `maker` or by the crate of an example |
| `src/examples.rs` | the examples: name, words, picture, and the function that builds each |
| `src/files.rs` | the files of the page, as a list |
| `page/` | the page itself |
| [`viewer3d/`](viewer3d/README.md) | the 3D view, on three.js |

This is a small window, and not all that there will be. Full native support comes with glOS, which will be released as source available soon.
