# Faults below `ray`, not repaired there

`inspect` goes around both; `geom::crossing` still has them.

- `curve_and_surface` with the face of a ball of radius 7 about (0, 0, 0) and the line from (-20, 0, 7) along x, which touches the pole: `Err("the sides run along each other too closely to tell where they cross")` after a second or two. The same for a line through the tip of a cone, also along a generator.
- `curve_and_surface` with the bordered top face (z = 3) of a plate of 40 x 40 x 6 with a hole of radius 4 about the z axis, and the line from (3.9995, 0.0492, 10) down: one place, although it lies inside the hole. The borders are compared as polygons 0.001 mm close (`geom/src/crossing/area.rs`, `flat`).
