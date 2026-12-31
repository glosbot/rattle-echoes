# Found while the lattices were made

- `fill` with a function that is almost 0 over a whole room, as `|_| 1e-12` in a cube of 10 mm with a skin of 0.5 mm
  (step 2, limit 0.2), takes 16 s with `--release` and gives 300 mm³; the skin alone is 271 mm³, which `|_| 1e-6`
  gives in half a second.
