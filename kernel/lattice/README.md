# lattice: bodies from a function in space

Makes a closed mesh of all points where a function in space is below 0. Gyroids, walls and bars that repeat are such functions, and so is a body.

Lengths in millimetres, angles in radians.

## What it can do

- `mesh` makes a closed mesh of a function in a box. The net gets finer until each triangle, measured at seven points, is no farther from the true surface than a limit. No triangle goes through another one. Edges along the box and edges of the function stay sharp.
- `skin` gives gyroid, primitive and diamond as a wall of a thickness, or as one of the two halves of space. In `skin_by` the size of the cells and the thickness change from place to place.
- `struts` gives the bars of a cubic, body centred, face centred or octet cell, and `repeat` many cells as one list. `bars` makes a function of any list of bars, `bars_everywhere` of a cell that repeats without an end.
- `join`, `common`, `cut` and `join_round` make one function of two, `inside` makes one of a solid.
- `fill` puts a lattice into a solid, with a solid skin or without. `fill_body` gives a body, whose outer faces keep their exact surfaces.
- `Lattice::body` makes a body for `body::cut` and the writers of files, `Lattice::of` goes back. `Lattice::moved` puts it at another place before a body is made of it.

## What it cannot do

- A wall or a gap thinner than the limit counts as nothing, and so does a piece or a room that is smaller than it.
- An edge that the net does not find is cut off by at most the limit.
- Walls of a skin are at most a fifth of the smallest side of a cell.
- A mesh of more than a million triangles took 34 seconds and 3 GB of memory.
- As a body a lattice has one plane for each triangle. It knows nothing of round bars any more.
- Bars that meet in many edges are slow, most of all with a small limit: eight octet cells take 17 seconds within 0.1 mm, and 104 within 0.03 mm.
- The distance is measured at seven points of each triangle, so between them it can be a little more than the limit. The surfaces inside a body of `fill_body` are right to 1.25 times the limit.
- A box or a body that cuts through a skin or a bar can leave metal there that is thinner than the limit, with torn borders. Whole cells, or a solid end that is part of the function, avoid it.
- In a shallow inner corner a thin false tunnel no wider than the limit can stay.
- `fill_body` without a skin cuts the lattice with the body. When that cut goes wrong it is an error (`Fault::Broken`) with the place, and no wrong body.
