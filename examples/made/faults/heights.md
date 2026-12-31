# Found while writing the table of heights

## `body::measure` can give a box that is 0.0011 mm low on a wide, flat spline face

A table of 6 rows of 5 heights, `3 + 0.1 * ((i * j) % 3)` in row j and column i, cells of 50 x 40 mm, a floor at z = 2,
made with `feature::heights_smooth`. `measure(..).high.z` is 3.33555; the surface reaches 3.33663 (sampled at 2001 x 2001
places), and OpenCascade's box says 3.33663. `Patch::bounds` (body/src/measure/around.rs) looks for the top of a spline
surface only near the highest facets and says so in its comment: a rise lower than the facets, 0.002 mm, can be missed.
Here the facets are long on a flat face. The limit of the judges for a box is 0.001 mm.

## Stretched balls get very many triangles

A sphere of radius 10 has 102,912 triangles. Stretched by (3.5, 2.3, 1.1) with `feature::transformed` it is a spline
surface with 915,712 triangles, and `measure` of it takes about 4 s. The method is that of `allow_shrinkage`; the
facet rule (0.002 mm) of the kernel decides the number, and it grows with the parametrisation near the poles.
