# Body from curved faces: sewing within a wide limit

## A sewn body whose own faces are too far from their surfaces

- Input that shows it: the shade of `lamp` (58 flat faces, corners up to 0.45 mm astray), `sew` with the limit
  1 mm. Not made smaller: the smallest number of faces that shows it is not known.
- What came out: `sew` gives a body without an error. A later step or check then refuses it: "triangle 33 is
  0.018033801445499827 mm away from the surface that it should lie on" (the limit is 0.01 mm).
- What should have come out: a refusal by `sew` itself, or faces that fit their moved corners.
- With a limit of 0.4 mm or less (corners up to 0.18 mm astray) the body passes every check. The lamp stays there.
- Also there: the STEP file bends one edge by 0.018 mm to reach its corner. `made/from_faces.txt` has that line.
