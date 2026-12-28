# Faults met while writing the designs of `surface_measure`

## Thickening a simple saddle surface does not end

Smallest input: the Bezier patch of degree 2 x 2 with these 9 points (u along x, v along y)

```
(-130, -100, 256) (-130, 0, 320) (-130, 100, 256)
(   0, -100, 200) (   0, 0, 264) (   0, 100, 200)
( 130, -100, 256) ( 130, 0, 320) ( 130, 100, 256)
```

made into a sheet with `stitch_pieces(shapes, &[Piece::whole(patch)?], 1e-6, false)` and then
`feature::thicken(shapes, &sheet, 4.0, true)`.

Should: a solid of 8 mm wall within seconds.
Came out: no answer. The program was stopped after more than 6 minutes (optimised build, one processor busy all the time).

The design `saddle_stool` uses a solid between the patch and a lower copy of it instead, closed by four walls between
their edges; this is made in 1.3 s.
