# mesh_make

## No fault of the kernel: a pinion with too few teeth

`mesh_make_pinion` with 9 teeth was refused, "an outline crosses itself or another one near (-0.117, 0.481)". That is
right: the holes of the design reach to 0.74 of the pitch radius, and with 8 or 9 teeth the gaps between the teeth lie
deeper than that. The mistake was the design's; its setting starts at 11 teeth now.
