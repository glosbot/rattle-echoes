# move_face

## A rounding over the joint of two bars with round ends is refused (fillet, met while building the crank)

- Input: two rounded rectangles of 10 mm height and corner radius 14, x -17..105, y -15..15 and x -15..15, y -17..86,
  joined, then all edges of the top rounded with 2 mm.
- Came out: refused, "a bevel or rounding that ends at a round wall is not written yet".
- Should have: a body.
- The design draws one outline with tangent arcs instead.
