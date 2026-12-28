# Found while checking the kept sizes of `curve_extend` and `curve_cut`

## The area of a body swept along a bent spline depends on the compiler in the eighth digit

| part | area, built by Rattle | area, built by Rust |
| --- | ---: | ---: |
| `curve_extend_road_ramp`, Ramp kerbs | 4199.381499 mm2 | 4199.381458 mm2 |
| `curve_extend_road_ramp`, Added kerbs | 3509.328559 mm2 | 3509.328567 mm2 |
| `curve_cut_coaster`, Rails of piece 2 | 2150.293404 mm2 | 2150.293215 mm2 |

Six more rails of the coaster differ as little. The volumes are equal to all digits that are written, and so are all sizes of
the other designs of this task that were compared.

`body::measure` promises areas of splines to a millionth part, and all of these keep to that (at most 9e-8 apart). But the test
`every_design_has_the_sizes_that_were_kept` asks for a thousand millionth part. So the kept sizes of these two operations are those
of the program built by Rust, which also builds the test. With the numbers of the other compiler this test fails.

Why the last digits differ so much (the surface itself, or where the counting of its area stops): NOT RUN.
