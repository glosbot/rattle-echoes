# Faults that `check` found below it, not repaired there

- `faces::body` with the solid "Tee" of the STEP file of the design `hole_pipe_tee` at its start values (`read` it, then give its triangles anew): the check finds one flat triangle (height 9e-16 mm) at (0, 14.125, 0) and two places at the same point where a border comes to 0 mm from itself (face 9, edges 13, 15 and 16, which meet there). The tee as the kernel builds it has none of them. A smaller input was not looked for.
