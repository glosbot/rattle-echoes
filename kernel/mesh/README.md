# mesh: triangle meshes

Repairs, changes and joins meshes of triangles that come from files, and makes exact bodies of them.

Lengths in millimetres, angles in radians.

## What it holds

| | |
| --- | --- |
| `unclean::{join, cut, common, solid}` | joins, cuts and intersects closed meshes with any other fault: crossing themselves, overlapping, inside out, with doubled triangles or points on sides. Decided with whole numbers, so never wrong by rounding; the result is closed and crosses nothing |
| `unclean::Inside`, `Arranged` | what counts as inside: gone around to the left, at all, or an odd number of times; several results from one arrangement |
| `unclean::touches` | the pairs of triangles that cross or touch each other where they should not |
| `repair::faults` | counts what is wrong: points in one place, empty, doubled and turned triangles, crowded sides, holes, crossings |
| `repair::repair` | joins points, sews borders, turns triangles, closes holes flat or round like the skin beside them, resolves crossings, drops doubles, thin triangles and crumbs |
| `to_body::flat` | an exact body with one flat face for all triangles that hang together in one plane |
| `to_body::body` | an exact body whose planes, cylinders, cones, balls and rings are found with their places and sizes and meet in exact edges |
| `to_body::body` with `Rest::Laid`, `to_body::free` | smooth free surfaces over what is left, or over everything |
| `outlines::outlines`, `slices` | where one plane, or a stack of them, cuts a mesh: closed and open lines with their lengths and areas; exact also where the plane goes through corners, sides and whole triangles |
| `outlines::regions`, `curves` | the areas inside the lines with their holes; lines, arcs and splines laid through the points within a distance, for sketches |
| `reduce::reduce` | fewer triangles within a tolerance: as few as a distance allows, or down to a number. Edges, borders and groups stay as lines |
| `reduce::apart` | the largest distance between two meshes, in both directions, over all points of their triangles and not only at corners |
| `even::even`, `refine`, `quality` | even triangles with sides of one length, or shorter where the skin bends; cutting long sides alone; how even a mesh is |
| `smooth::smooth` | a smoother surface with the same volume: gently, strongly, or with flat sides and crisp edges out of noise |
| `wall::wall` | a wall of a given thickness inside or outside a mesh or on both sides, with round or sharp outer edges; an open mesh becomes a plate |
| `wall::offset` | a closed mesh that is larger or smaller all around |

`to_body` takes the corners of a mesh as exact points on the skin of the part, as a CAD program writes them. `ToBody::near` says how exact they are (0.0001 mm at first, enough for the 24-bit numbers of an STL file up to about 1 m).

## Example

```rust
use body::Shapes;
use mesh::{repair::{Repair, repair}, to_body::{Rest, ToBody, body}};

fn exact(shapes: &mut Shapes, loose: &body::Mesh) -> num::Result<body::Body> {
    let (closed, report) = repair(loose, &Repair::default())?;
    println!("{} holes closed", report.closed.len());
    // Known surfaces first, free ones within 0.01 mm over the rest
    let made = body(shapes, &closed, &ToBody { rest: Rest::Laid(0.01), ..ToBody::default() })?;
    let [planes, cylinders, cones, balls, rings, free] = made.kinds;
    println!("{planes} planes, {cylinders} cylinders, {cones} cones, {balls} balls, {rings} rings, {free} free");
    Ok(made.body)
}
```

## How a body is found

1. Triangles in one plane become a patch. From a patch and its neighbours a cylinder, cone, ball or ring is guessed, laid through the corners by least squares (Levenberg and Marquardt), and grown over all patches that fit.
2. Axes and sizes that are parallel, in one line or whole thousandths of a millimetre within what the points allow become so.
3. Neighbouring surfaces are joined at lines, circles, ellipses or splines on both. The body is compared with the mesh; one that lies elsewhere is refused.
4. For free surfaces the skin is cut by planes into charts that can be seen from one side. Between its corners a skin is estimated with surfaces of the fourth degree (Cazals and Pouget, Estimating differential quantities using polynomial fitting of osculating jets, 2005). Each chart gets one spline surface of the third degree, by least squares: borders, corners, tangent planes, and a little against bending.

## Limits

- `unclean` needs closed meshes; `repair` closes them. Coordinates count to a 10^-13th part of the size of the whole.
- A part of a round surface that shows too little of itself (three steps of a cylinder, a ring with fewer than three) stays flat or free. Four rows and more of short cones, one behind the other, are a free skin.
- A bore cut into triangles leaves corners beside its wall. They are allowed for on planes and round walls, not on free ones: there they count as corners of the skin.
- Free surfaces go through the corners within the given distance; between them they are as good as the mesh is fine. Two of them meet with nearly the same tangent planes; `Made::kink` says how nearly. A mesh with more noise than the given distance is refused: make it smooth first.
- `outlines`, `reduce`, `even`, `smooth` and `wall` take meshes with one or two triangles at a side; all but `outlines` refuse one that crosses itself. `repair` mends both.
- `reduce` and `even` promise their distance in both directions and measure it again at the end. 100,000 triangles take about 15 s at a distance that leaves 4,500; 20,000 take 2 to 3 s.
- `smooth` keeps the volume of closed parts to 12 digits, not that of thin ribs one by one. It moves points and leaves the triangles as they are.
- `wall` with round corners is exact on flat sides and lies up to `within` inside the round; along a skin of many small triangles the thickness may differ by twice as much. Sharp corners where more than three sides do not meet in one point are refused. A place that stays too thin after eight rounds of filling is refused with its coordinates. A wall inside is always round along inner edges, as a wall of one thickness has to be.
- Free surfaces take longer than a second or two: 0.8 s for a dome on a rod, 3 to 4 s for an egg or a vase, 11 s for a grip with finger grooves, 20 s for a bent oval ring with 66 faces. Most of it goes into the triangles of the finished faces, 0.002 mm fine, which the crate `body` makes.
- Some free skins are refused although they are clean: where a border between a patch and a known surface does not close (a low bar with three lobes, for example), and where the mesh is too coarse.
- Bodies without free surfaces take 2 to 3 s for 40,000 to 115,000 triangles.
