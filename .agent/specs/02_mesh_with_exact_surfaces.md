# A mesh that knows its surfaces

```
Shapes                         Body
  surfaces: plane, cylinder…     points      64-bit, within 0.002 mm of the true surface
  borders: curves where          triangles   three points each
           faces only touch      surfaces    for each triangle: the number of its surface
```

**Cut and join work on the triangles.** They are simple, and every side can be decided exactly.

**Faces, edges and sizes come from the surfaces.** A face is the triangles of one surface that hang together. An edge is where two of them meet: an exact line, circle or ellipse, otherwise a spline through places on both. The volume of a cylinder is that of the cylinder, not of its facets.

So a hole stays a cylinder after a hundred cuts, and STEP gets a cylinder.

What follows from it:

- Bodies of one design share one `Shapes`. Equal surfaces get one number, however they were written. A body does not know its `Shapes`: an operation refuses a surface that is not there, and a body that lies on fewer than one in ten of the surfaces it names (`Fault::Argument`). A wrong table that fits by chance is not noticed.
- Two bodies that share a round surface need the same facets on it. The facets depend on the surface and its place, never on who made it.
- After each operation the result is checked: closed, every edge with two triangles, a volume between two wide bounds, and one point of each body on the right side. If not, there is an error that holds the two bodies (`Fault::Broken`). A closed result that crosses itself can pass.
