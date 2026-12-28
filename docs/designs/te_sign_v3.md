# te_sign_v3

A sign of plywood, 2 m wide and 2.5 m high, with an iceberg on it and light behind. Every layer is cut from sheets of 4 x 8 feet, in two halves.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/te_sign_v3-dark.png">
  <img src="../pictures/te_sign_v3-light.png" width="800" alt="A tall sign in the outline of an iceberg, with strips of wood in front of clear panels">
</picture>

```
cargo run --release -p maker -- build te_sign_v3                             # needs the font Arial for the labels
cargo run --release -p maker -- build te_sign_v3 --fonts FOLDER              # when it is somewhere else
cargo run --release -p maker -- describe te_sign_v3
```

Without Arial, switch the labels off: `enable_gt_annotations=false enable_build_book=false enable_hole_labels=false pb_hole_labels=false td_hole_labels=false`.

## What was compared

| With | What | Result |
| --- | --- | --- |
| [corners that Fusion 360 gave for the version in Python](../../designs/te_sign_v3/tests/te_sign_v3_panels_asbuilt.json) | every corner of the 11 panels | within 0.0001 mm |
| its own page | 45 bodies, their names and heights, 74 lights, the pairs of bodies that run into each other | equal |
| what Fusion 360 measured on the version in Python | 99 numbers | equal, but you cannot repeat that here |
| a STEP file of the whole sign from Fusion 360 | | NOT RUN: there is none |

[Its page](../../designs/te_sign_v3/README.md) says what it is meant to be, and names what in the version in Python looks like an oversight and was kept.
