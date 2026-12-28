# Faults seen while writing the designs for Scale

- **STEP writer, note on hollow turned bodies.** Input: the outline of the nesting doll (`patterns/scale/doll_shape.rs`,
  three tangent arcs turned a whole turn), minus the same body scaled by 0.9 about its middle, minus a wedge of 100
  degrees, cut into colour slabs at the heights 29 and 37 mm. Out: "other programs read 8 faces as another part of their
  surface", with areas that differ by 0.001 %. Should be: the same faces. OpenCascade still measures the file EQUAL.
