# mesh_make

- `feature::moved` with `feature::scale(Vec3::ZERO, 10.0)` on a curved body (smallest: a cylinder of radius 0.3 mm, or any joined part with round faces that small) is refused: "scaling a curved body by 10, which needs finer facets, is not written yet (package feature)". Expected: the body ten times as large, with finer facets. The designs build the part again at the larger size instead.

## No fault of the kernel: a pinion with too few teeth

`mesh_make_pinion` with 9 teeth was refused, "an outline crosses itself or another one near (-0.117, 0.481)". That is
right: the holes of the design reach to 0.74 of the pitch radius, and with 8 or 9 teeth the gaps between the teeth lie
deeper than that. The mistake was the design's; its setting starts at 11 teeth now.
