# Faults of the kernel met while making the designs of `approximate`

## thicken refuses some panels of a corrugated surface

A surface `SplineSurface::extruded(curve, (0, 70, 0))`, where the curve is `Spline::through` 25 points
(x = 30 s - 90, z = 120 + 6 cos(2 pi s), s = 0 to 1) with the directions (1, 0, 0) at both ends, then `simpler(0.05)`,
thickened by 1.5 mm from its facet sheet (distance 0.01).

Came out: "face 0 (a spline surface, ...) moved with a free border that comes to a sharp edge at a slant, at (-60, 0, 126)
is not written yet (package feature)". All borders are square to the surface or differ from it by a hair.
Expected: a solid. Other numbers of the same shape thicken.

The design `shelter` bounds each panel by the front edge of the lean surface and a copy 1.5 mm higher, and extrudes that
area.

## Seen on the way, not the kernel's fault

OpenCascade measured a thickened corrugated sheet with many knots as one solid 0.6 % too large (21155 instead of
21023 mm3); a fine mesh of the same OpenCascade shape gave 21019 mm3, so its integration was off, not the file.
