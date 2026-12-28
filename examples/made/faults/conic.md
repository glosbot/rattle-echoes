# conic: what the kernel does slowly

Nothing was found wrong. Two things are slow.

- **Volume of a turned hyperbola.** `body::measure` of the solid that `revolve` makes from a closed outline with two
  pieces of `geom::Hyperbola::piece` (tip at radius 38 and height 128, through radius 68 at height 24, up to height
  185, the second one 4 mm further in) takes about 12 s. The revolve itself takes about 1 s. It gives the right volume:
  140321.267751 mm³ for a turn of 280 degrees, by formula 140321.267750. It should take well under a second. The design
  `conic_cooling_tower` does not ask for the volume.
- **Pipe along a conic.** `feature::pipe` with a round section of 5 mm along a half arch drawn by
  `sketch::shapes::conic` (ends (-38, 16) and (0, 68), tangents meeting at (-38, 68), fullness 0.25, 0.5 or 0.75),
  stood upright. Six such pipes made a design take more than 5 minutes to run once instead of 4 s, and its STEP file was
  6 MB. A single pipe was not timed. The design `conic_arch_bridge` has flat stone rings between two conics instead.

## Where OpenCascade measures inexactly, not the kernel

- **Bridge.** With a fullness of 0.75 `judge.py` said DIFFERS for the wall: 626526.440 mm³, the kernel 625900.221. The
  area under the rational curve, added up numerically without either program, gives 625900.221 mm³ and 76665.296 mm²,
  the same as the kernel; the exact integration of OpenCascade (`VolumePropertiesGK`) gives 625900.221 mm³ too. Its
  quick rule has too few places on one long, strongly bent conic. The design starts at a fullness of 0.65, where the
  quick rule agrees as well (EQUAL); the slider still goes up to 0.85.
- **Cooling tower.** NEAR: 278040.441 mm³, the kernel 278068.174 for all five solids. The volume of the shell is proven
  by the formula above. The other four solids were not measured in another way: NOT RUN.
