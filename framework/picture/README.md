# picture: from solids to a picture

Draws bodies with their looks, from where a camera stands, into coloured dots. No graphics card, no library, no threads: the same scene gives the same picture on every run, to the last bit.

```rust
let scene = Scene { shapes: &shapes, looks, items: vec![Item { body: &plate, place: Matrix::IDENTITY, look: 0, own: vec![], opacity: 1.0 }] };
let camera = Camera {
    eye: Vec3::new(120.0, -200.0, 150.0),
    target: Vec3::ZERO,
    up: Vec3::Z,
    lens: Lens::Perspective { angle: 0.5 },
};
let style = Style { background: Colour([51, 61, 74]), floor: None, edges: true, corners: true };
let picture = picture::draw(&scene, &camera, 1600, 1000, &style)?;
let file = io::png::write(&picture)?;
```

`cut_out` makes a picture without a ground out of two of them, for a page of any colour.

[`examples/lamp.rs`](examples/lamp.rs) draws a ball on a plate: `cargo run --example lamp -- FILE.png`. A file of looks, as the crate `material` reads it, may follow as the second word.

Lengths are in millimetres, angles in radians. A look comes from the crate `material`, a body from the kernel.

## How

| Step | File |
| --- | --- |
| Where a point of space lies in the picture, and the line of sight through a dot | [`camera.rs`](src/camera.rs) |
| Which triangle is seen: 16 places in each dot, the nearest one counts. Bands of 16 rows, so the memory does not grow with the height | [`raster.rs`](src/raster.rs) |
| Which way the wall faces there: from the exact surface of the body. The triangles only say which surface it is and which side is outside | [`normal.rs`](src/normal.rs) |
| Where faces meet: black lines 1.4 dots wide, as far as nothing opaque lies before them | [`line.rs`](src/line.rs) |
| Bodies of thousands of small flat triangles, such as lattices and scans: no line between two of them that meet at less than 40 degrees, and none that ends after fewer than six edges; the light goes evenly over them | [`net.rs`](src/net.rs) |
| The light around the scene, all of it formulas: what a matt or a rough wall gets is worked out, not gathered from samples, and has no grain. The light for matt walls goes with the eye, so a wall that faces it is equally bright from wherever one looks. What a wall mirrors stands still in space: an even floor and a dark sky with three soft lamps. The z axis points up | [`room.rs`](src/room.rs) |
| What the look makes of it: its colour, metal, roughness, a clear coat, sheen, light of its own, and how much goes through on a way inside | [`paint.rs`](src/paint.rs) |
| Darker inner corners and gaps: how much of a half ball on the wall lies behind what the eye sees, found on a copy of the picture with a quarter of its width and height | [`corners.rs`](src/corners.rs) |
| Clear bodies before what is behind them, from the back to the front, in amounts of light ([`light.rs`](src/light.rs)); light on the floor; and the mean of what the 16 places show, in values of a screen, so that a black line is as wide on a light wall as on a dark one | [`draw.rs`](src/draw.rs) |

A wall is lit once in each dot in which it is seen, in the middle of the places that show it. On a spline surface the exact normals are those at the corners of the triangles, with an even change in between, because the way from a point to such a surface is long.

## Limits

- The outline of a round body is that of its triangles: up to 0.002 mm beside the true one with the facets that the kernel makes.
- A place may move, turn, mirror and enlarge evenly. One that distorts is refused.
- A picture has at most 16384 dots in each direction.
- Corners get darker because of what is seen in the picture only. What hides behind something else does not count, and the reach goes with the height of the picture and not with the size of the scene.
- The light that a matt wall gets from the lamps is right to about 0.005 of that from a white sheet; how much a rough wall mirrors comes from a fitted formula (Karis, 2014).
- Two walls in exactly the same place: the one that comes first in the scene is seen.

## Not written yet

- Shadows of the lamps, and other bodies in what a wall mirrors: it mirrors the room only.
- Light that bends on its way into a clear body, and rough glass that blurs what is behind it.
- Of a look: patterns, layers of a print, fine lines that draw out a reflection, and pictures on the surface.
- Hidden edges, and outlines where a round wall turns away from the eye.

## Tests

`tests/outline.rs` compares where things lie with places that are worked out by hand, `tests/shading.rs` how light a ball and a tube are with a sum over all directions, `tests/clear.rs` what goes through a body with the law of absorption. `tests/edges.rs` looks at the lines, `tests/corners.rs` at darker corners and the light on the floor.
