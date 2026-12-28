# Faults of the kernel found with `loft`

## The STEP file of a smooth closed loft that comes back turned is not valid (`io::step`)

Smallest input: six squares (corners 5.66 mm from their middle) stand across a circle of radius 17 mm in a vertical plane, each turned by 15 degrees more than the one before, so that the last leads back to the first turned by a quarter. `loft` with `closed`, not ruled, no guides.

- What came out: OpenCascade calls two of the four faces of the ring not valid and measures another volume (4901 mm³ for the ring).
- What should have: the volume that `body::measure` gives.
- `trophy.rs` therefore uses the straight loft (`ruled`), which OpenCascade measures as the kernel does.

## A twisted closed loft along a closed centre line is refused as crossing itself

Smallest input: eight squares of side 8 mm stand across a circle of radius 17 mm, turned evenly by half a turn over the round. `loft` with `closed`, not ruled, the circle as `centre_line`.

- What came out: `the skin crosses itself near -0.019 3.999 34.000, between section 8 and 1 and between section 1 and 2`.
- What should have: a twisted ring, as without the centre line. A square of 8 mm cannot reach itself across a circle of 17 mm.

## The STEP file of a cut loft along a centre line is not valid where the cut runs along the seam (`io::step`)

Smallest input: a ring of two circles (radii 12 and 10.5 mm) at both ends of a centre line that goes 24 mm up and then 34 mm along x; `body::cut` takes away everything with y < 0, and the circles begin at +x.

- What came out: two solids not valid, volume 7305 instead of 9301 mm³ over the four lofts of `range_hood.rs`.
- With circles that begin at -y, in the part that is cut away, the file is right (NEAR). `range_hood.rs` does that. The same cause as the first fault in `extrude.md`.

## Slow: smooth lofts through several splines

A hull 225 mm long through five frames (a spline and a line each) and an edge takes about 12 s for the loft and 7 to 9 s more for `body::measure` (260000 triangles; kernel built without optimising). The time grows with the size of the body, so `sailing_boat.rs` is a small model.
