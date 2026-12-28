# maker: the program

Lists the designs, says what can be chosen in each, and builds them into files.

    maker list
    maker describe hello_box                     the settings with their defaults and ranges; --json for another program
    maker build hello_box                        writes hello_box.step, .stl, .3mf and .glb into out/hello_box
    maker build hello_box width=80 lid_enabled=false --out boxes
    maker build te_sign_v3 --fonts FOLDER        letters are looked for in this folder first, then in those of the system

`build` prints each body with its size, volume and number of faces, then the files, and then what a reader has to know:

| | |
|---|---|
| `said` | what the design itself writes into its log |
| `hidden` | a body that is switched off, so it is in none of the files |
| `missing` | something that the design asked for and that we cannot do: the shape is not complete |
| `broken` | a check of our own failed: the shape may be wrong |
| `refused` | an answer in Fusion's name that the design may have expected, and built on |
| `assumed` | a rule of ours that nobody has compared with Fusion |
| `not exact` | a face that stands in the STEP file with flat facets |

It ends with 0 when the files are written and nothing is missing or broken, with 1 otherwise, and with 2 when the words make
no sense.

## Another design

1. Write it in a crate of its own, as [`hello_box`](../../designs/hello_box), [`te_sign_v3`](../../designs/te_sign_v3) and
   [`icefinder_v0`](../../designs/icefinder_v0) are: a page with its intent, a `Model`, and tests with numbers worked out by hand. The
   layer that it is written with is described in [`cad`](../cad/README.md).
2. Name the crate in `Cargo.toml` here, and add the design to the list in `src/list.rs`. When it reads files, the crate
   keeps them as texts, and they stand in the list beside it.

## Parts

`src/list.rs` has the designs, `command.rs` reads the words, `describe.rs` prints the settings, `make.rs` builds and
writes, `fonts.rs` knows where the fonts are. The looks and materials are the plain ones of [`material`](../material).
