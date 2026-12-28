# Found while writing the designs of `measure`

## `thicken` of one flat face of a solid is refused

Seen on the phone cover (`phone_cover.rs`, start values). `offset(cover, [face], 0.0)` for each of the four hanging faces, then
`thicken(sheet, 0.4, false)`.

What came out: `straight lines across an edge that is not smooth, near (66.47, 36.89, 17) is not written yet (package feature)`.
The place lies on the outer corner arc of the flat underside of the lip.

Expected: a flat plate 0.4 mm thick, because the sheet is one flat face between lines and arcs.

A smaller input, and the cause: NOT RUN. The design shows the faces as a surface body from `offset(.., 0.1)` instead.
