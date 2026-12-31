# conic

## Where OpenCascade measures inexactly, not the kernel

- **Bridge.** With a fullness of 0.75 `judge.py` said DIFFERS for the wall: 626526.440 mm³, the kernel 625900.221. The
  area under the rational curve, added up numerically without either program, gives 625900.221 mm³ and 76665.296 mm²,
  the same as the kernel; the exact integration of OpenCascade (`VolumePropertiesGK`) gives 625900.221 mm³ too. Its
  quick rule has too few places on one long, strongly bent conic. The design starts at a fullness of 0.65, where the
  quick rule agrees as well (EQUAL); the slider still goes up to 0.85.
- **Cooling tower.** NEAR: 278040.441 mm³, the kernel 278068.174 for all five solids. The volume of the shell is proven
  by a formula (`a_turned_hyperbola` in `kernel/feature/tests/sweep_faults/speed.rs`). The other four solids were not measured in another way: NOT RUN.
