# Emboss: what the kernel refuses or gets wrong

- `cut(beaker with raised marks, plain beaker)` with the bodies of `solids/emboss/measuring_beaker.rs`, to get the marks as a
  body of their own, gives a face without width at (4.68, -35.56, 88.44), which the STEP writer refuses. The design cuts with
  a cone 0.02 mm larger instead.
