# Faults of the kernel that the designs of `patch` met

## A trimmed patch is sometimes never filled with triangles

A patch of `geom::patches::filled` over one oval border in a bent panel (`mirror_hole`: 60 x 32 mm, `Smooth::Curved`), made a face
with that border as its outline by `feature::surface::stitch_pieces`, or the `offset` of that face.

- Came out: nothing within 45 s, although the patch has only 13 x 10 points. With 52 x 32 mm the same takes a second.
- Should have: a face with about 1,500 triangles, as with the other sizes.
- Where: a sample of the stack shows `area2d::triangulate::ties::find_view` below `tie_holes`, `body::faces::net` and
  `surface::stitch::joined`. It may be the same fault as in `thicken.md`, whose input is much smaller.

Way round: the whole patch gets its thickness first, and a solid cuts it off at its border.

## Smooth patches follow a waved border less exactly the more waves it has

A round wall of 24 mm radius with 5 waves of 1.5 mm to each side, closed by `filled` with `Smooth::Tangent`: refused, because the
finest patch (64 cells) stays 0.0012 to 0.0021 mm beside the border, more than the 0.001 mm that was asked for; with 8 waves of
2 mm it stays 0.013 mm beside it. The error says so, and nothing wrong comes out. It is a limit, not a wrong result.
