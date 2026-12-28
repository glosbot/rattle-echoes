# hello_box: a box with a lid

The smallest complete design. This page is its intent, the source of truth: what the box is meant to be, and why. The code
in `src/hello_box.rs` follows it, and a test compares the table below with the settings in the code.

All lengths are in millimetres.

## Shape

- **Base**, the body `hello_box_base`: a block of `width` × `depth` × `height`, centred on the origin, standing on z = 0.
  A cavity of `width - 2 wall` × `depth - 2 wall` goes from z = `wall` up through the top. That leaves a floor and four
  walls, all as thick as `wall`.
- **Lid**, the body `hello_box_lid`, only with `lid_enabled`: a plate of `width` × `depth` × `wall` and on it a lip as high
  as `wall`. The lip is the cavity less `lid_clearance` on each side. The lid lies 10 mm beside the base with its lip up,
  so both print flat without support.
- Refused: walls that leave no cavity, a floor as high as the box, and a clearance that leaves no lip.

## Settings

| key | default | from | to | step | meaning |
|---|---|---|---|---|---|
| `width` | 60 | 20 | 200 | 1 | outside, along x |
| `depth` | 40 | 20 | 200 | 1 | outside, along y |
| `height` | 30 | 10 | 100 | 1 | outside, of the base |
| `wall` | 2 | 1 | 5 | 0.5 | walls, floor and the plate of the lid |
| `lid_enabled` | true | | | | whether there is a lid |
| `lid_clearance` | 0.2 | 0 | 1 | 0.05 | gap between lip and cavity, on each side |

## Checked

`tests/hello_box.rs` compares volumes, sizes and faces with numbers worked out by hand, asks at chosen points whether there
is material, and does so again with other settings.

    cargo test -p hello_box
