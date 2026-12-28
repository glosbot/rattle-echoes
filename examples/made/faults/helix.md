# Faults met while building the examples of `helix`

## A pipe along a large helix is very slow

Input: `feature::pipe` with a round section along the segment of a `Helix::cylinder`.

- Radius 900 mm, tube 60 mm with a wall of 3 mm, 1.25 turns (a real handrail): 10,030,080 triangles, about 150 s for
  the pipe and about 190 s for `measure`
- Radius 13 mm, wire 2 mm (a spring): about 20 s

Expected: about the same time for the same shape at any size. The number of triangles grows with the size of the part.
`feature::sweep` with a rectangular section along the same kind of path took 0.3 s.

The staircase is therefore a model of 1:50, and the button is small.

## The area of a thin sweep along a helix is only right to 7 digits

Input: `feature::sweep` with a square section of 0.45 mm along the segment of a `Helix::cone` (the part "Bare helix" of
`helix_push_button`; `helix_spiral_stair` has another one, 0.6 mm along a cylinder), then `body::examine`.

| Part | Built with Rattle | Built with the normal Rust compiler |
| --- | --- | --- |
| push button, area | 210.779958 mm² | 210.779964 mm² |
| spiral staircase, area | 387.444878 mm² | 387.444859 mm² |

The volumes are the same to all six decimals, and each program gives the same area every time. A more exact path
(`segment(1e-5)`, `segment(1e-6)`) does not make the difference smaller; in other settings it is up to 0.00008 mm².

Expected: the same area to six decimals, as for all other parts of these designs.

What follows: `made/helix.txt` holds the numbers of `make`, which is built with Rattle, so the ignored test
`every_design_has_the_sizes_that_were_kept` fails at these two parts. It allows 0.000002 mm² and a billionth of the size.
