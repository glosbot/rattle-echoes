# Cases with exact answers

141 small cuts, joins, intersections and splits that usually break a kernel: faces in one plane, shared edges and corners, a tool that ends in the face, a hole that touches a wall, cavities, bodies that fall apart, slivers, gaps of a thousandth of a millimetre, a plate a kilometre away.

The answers were computed with fractions (OpenSCAD with CGAL) and rounded once, when they were written down; 110 of the volumes were also worked out by hand. All corners lie on multiples of 1/1048576 mm.

Bodies with curves, and every newer operation, are judged by OpenCascade and OpenSCAD together: [`judges/README.md`](judges/README.md) tells how, and `judged/` holds their answers.

## A file

One case per file, one item per line, words separated by blanks, millimetres. `cases.rs` reads them with the standard library only.

| Line | Meaning |
| --- | --- |
| `case NAME`, `why TEXT` | name and purpose |
| `thin` | something in it is thinner than 0.00001 mm: compare the volume only. A kernel may leave such a layer out, and then area, box and counts change |
| `solid NAME POINTS TRIANGLES` | a closed mesh; its lines `v x y z` and `t i j k` follow. Corners are counted from 0 and go counter-clockwise seen from outside. A closed cavity is a second shell that looks inwards |
| `sheet NAME POINTS TRIANGLES` | an open mesh to split with; its front is where the triangles look |
| `plane NAME x y z nx ny nz` | a point on it and its normal, which does not have length 1; its front is where the normal points |
| `result cut a b c ...` | a without all the others |
| `result join a b ...`, `result common a b` | all together; what both share |
| `result front a b`, `result behind a b` | the two sides of a, split by the plane or sheet b. To split by a solid is `common` and `cut` |
| `volume`, `area`, `centre x y z`, `box x y z x y z` | of the result; centre and box are missing if nothing is left |
| `bodies` | pieces of material. Two that share only an edge or a corner are two |
| `cavities` | closed empty spaces. Two that share only an edge or a corner are two, and one that only touches the outside is still one |
| `faces` | flat faces, after neighbours in one plane are merged |
| `body VOLUME x y z` | volume and centre of each piece, if there are several |
| `end` | the last line |
