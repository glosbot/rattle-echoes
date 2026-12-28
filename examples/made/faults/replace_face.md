# replace_face: a flat face by a cylinder, outline with rounded corners

A plate from z = 0 to 10, its bottom replaced by a cylinder of radius 50 whose axis is along x at z = -50
(`Target::Surface`). The outline is a rectangle of 96 x 66 mm.

| Outline | Holes | Came out | Should have |
| --- | --- | --- | --- |
| corners rounded with 12 | none | right | |
| sharp corners | four of 11 mm at (±32, ±20) | right | |
| corners rounded with 12 | four of 11 mm at (±32, ±20) | refused: "the body would cross or touch itself near -44.286 -27.976 -8.559" | the plate with a hollow underside; it does not cross itself |
| corners rounded with 6 | none | refused: "a face with 1 borders that run around its surface is not written yet (package body)" | the same |

With corners rounded with 16 or 20 and holes, some cylinder radii from 42 to 80 work and others are refused in the
same way. The design `saddle` cuts the corners off straight instead; that works for all radii tried.
