# area2d

Flat areas bounded by lines, circles, ellipses and splines, all in the plane z = 0. Uses `num` and `geom`.

- **What curves enclose** (`enclosed`): every smallest area between curves that cross, touch, end on each other or lie on each other, with its holes, size and centre.
- **Several of these areas as one** (`together`): the curves between them go, and a curve on which others ended is one piece again. More exact than to join their borders, because no corner was moved before.
- **Join, cut, intersect** (`join`, `cut`, `common`): of areas given by their borders, which may cross themselves. A point belongs to a set of loops unless as many of them go around it one way as the other.
- **Convex hull** (`hull`): the smallest convex area around lines, arcs, ellipses, splines and points. Arcs stay arcs, and the straight pieces that the hull adds, numbered `BRIDGE`, touch them tangentially.
- **Minkowski sum** (`minkowski`): every point of one area moved by every point of another, also with inner corners and holes. Two arcs give an arc, lines move, and sums with ellipses or splines are splines within 0.0000001 mm. Not done: two curves that are both flat at the same direction (points of inflection that meet), and borders that come straight back on themselves; both end in an error.
- **Close a border** (`closed`): ends that miss each other by up to 0.00005 mm come to one corner, within 1e-9 mm. A larger gap is refused with its size. Everything that `enclosed`, `join`, `cut` and `common` give is closed like this.
- **Triangles** (`triangulate`): fills an area with holes, using the given border points and no others, so that neighbouring faces fit together. The triangles are Delaunay's. `triangulate_within` gives nothing when borders cross deeper than a limit, and knows that much sooner.
- **The area inside a loop of points** (`area_of`).

The curves stay exact: a border comes back as pieces of the curves that went in, each with the number of its curve. Only where two ends miss each other and their curves do not meet nearby either, like a line that runs beside an arc, one of the two changes, by at most 0.00005 mm. Points up to 0.00001 mm apart count as one, and a strip thinner than that is no area.

[moon.rs](../echoes_kernel/examples/moon.rs) shows how to use it.

## How it works

`enclosed` and `join` build a net: where any two curves meet, places are made (`meet`), curves are cut there, and pieces that lie on each other become one (`net`). Around each place the pieces are put in order, which gives closed rings; the rings are nested into areas (`finder`) and their pieces put together to whole curves again (`outlines`) that meet in their corners (`corners`). For joining, each piece knows how many more loops go around its left side than its right one. When curves run beside each other in just about 0.00001 mm, the net can contradict itself; then it is built again with a tenth of that distance, down to 1e-10 mm, and after that the answer is an error.

`hull` takes dense points on all curves, their convex hull, moves its straight pieces by Newton's method until they touch the curves, and checks the result against every curve. `minkowski` cuts areas with holes into parts without, takes the convolution of each pair of borders (Guibas, Ramshaw, Stolfi 1983; Wein 2006) and joins what it goes around. Against OpenCascade and OpenSCAD both are checked in the cases `openscad_area_*` of the crate `sketch`.

`triangulate` ties the holes to the outer border, cuts off ears and then flips edges. Which side a point lies on is computed without rounding.

## Tests

`tests/occ` holds 240 invented drawings with the areas that OpenCascade 7.8.1 finds in them; `tests/occ.rs` describes the format.
