# Found while writing the designs of `mesh_parts`

## A hole is closed with a side that the mesh has already

`mesh::repair::repair` with `Repair { gap: 0.0, near: 0.0, ..Repair::default() }` on an open mesh of two triangles with one common side:
points (0, 0, 0), (0.5, 2, 1), (1, 0, 0), (0.5, -2, 1); triangles [0, 1, 2] and [0, 2, 3].

What came out: `Ok`, one hole closed, and a mesh without any triangle. The hole with four corners seems to be filled along the
side from point 0 to point 2, on which both old triangles lie already, so old and new ones cancel each other. The same with
other widths (0.5, 2, 6) and heights (0.1, 1, 3).

Expected: a solid with four triangles, closed along the other diagonal, or an error that says why not.

## The scanned duck with an angle of 2 degrees

`scanned_duck.rs` with `angle` = 2 and triangles of 5 mm: the hole has one clean border with 454 corners, no point twice, and
`faults` finds nothing else. `repair` answers "mesh 1 is not closed: it has a border from (-24.0211, -11.8757, 4.0138) ...; repair
it first". The border alone, with a cone over it, is closed without a fault, so it depends on the triangles beside it. Whether the
cause is the one above: NOT RUN. The setting of the design begins at 5 degrees.

## Dropping narrow triangles leaves two triangles on the same corners

The same scan with triangles of 4 mm and `thin: 0.03`: "the repaired mesh is not sound: two triangles have the corners 7452 7453
7454". Without `thin` the repair works. Expected: the narrow triangle stays, as it does where dropping it would fold the skin. A
smaller input: NOT RUN. The design takes the mesh with its narrow triangles then.
