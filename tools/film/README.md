# film

Makes a film of a design from its own solids: the drawing comes line by line, every part comes to its place, and at the end the
design stands there with its materials. A house rises from its floor plan, a car from its views. The result is one HTML file that plays in a browser, and a
video from it.

```
python3 tools/film/page.py DESIGN.glb STORY.js OUT.html     # the page, with everything in it
node tools/film/video.mjs OUT.html look --at 2,9,20,46      # pictures of these seconds: look-0001.png and so on
node tools/film/video.mjs OUT.html film.mp4                 # the video, 1920x1080, 60 pictures a second
```

`page.py` needs Python 3.11 and nothing else. `video.mjs` needs Node 22, an installed Chrome, Chromium or Edge, and
[ffmpeg](https://ffmpeg.org) with libx264. Start it without words and it lists its options: `--size 1080x1920` for a phone, `--samples 4`
for a quick look. The browser runs without a window and sees only this computer.

In the page: the button or the space bar stops it, the arrow keys jump a second, dragging turns the house, the wheel or two fingers bring it closer, and two quick
clicks give the view back to the film. In a frame of another page the controls stay in sight, and the Escape key sends that page the
message `{ film: 'end' }`.

## What the design gives

A GLB file in millimetres with z upwards. Every part is a node with its name, its look and

| in the notes of a node | |
| --- | --- |
| `stage` | the number of the work that it belongs to, 0 first |
| `group` | a number for the parts that move together, such as those of one wall or one window |

The file itself has the plan in its notes, in `plan`:

| | |
| --- | --- |
| `outline` | corners `[x, y]` around the house, counter-clockwise |
| `walls` | `name`, `start`, `end`, `depth` to the left of that line, and `openings` with `kind` (`window`, `door`, `front`, `back`, `slider`, `closet`, `passage`, `counter`, `shutter`, `stage`), `facts` (a window: how many lights; a door: 1 or 0 for a hinge at the end with the larger coordinate, and for one that opens towards larger ones) and `sizes` (from, to, sill, head) |
| `rooms` | `name`, `corners`, the same as rectangles in `parts`, and the place of the name in `label` |

A part may be turned; its node then has a matrix with the rotation.

A look is found by its name: [`src/4-scene.js`](src/4-scene.js) has a list, `PATTERN`, with the ones that get a grain, joints or stones.
Others are plain colours. A story can give its own in `LOOKS`: colours in two tones, the pattern, how rough and how metallic.

## What the story says

`STORY.js` is one file with constants. Lengths of the plan are in millimetres, all others in metres, times in seconds.

| | |
| --- | --- |
| `ABOUT` | the title, a sentence for those who cannot see the film |
| `T` | from when to when the lines of the plan come, the walls rise, the materials come, the house opens, it gets dark; and the end |
| `STAGES` | one row for each stage, in their order: `from`, `to`, how long `each` part takes, what the command line `say`s, the `way` it comes (`rise`, `grow`, `wall`, `crane`, `sprout`, or from the side that `by` names), the `order` among its parts, and where it goes when the house is pulled `apart`; `way` may be a function of the part, `wall(part)` says which wall it rises with, `turn(n)` how it comes round |
| `KEYS` | the camera: at `t` it looks at `at`, so that a piece `w` wide and `h` high fits, from the angles `yaw` and `pitch` |
| `SITE` | what the shadows must reach, the round ground, which parts are lamps and how strong. Optional: `sheet` (the paper around the plan), `names` (where names stand), and pieces of GLSL for a place with its own ground: `land`, `sky`, `air`, `dust`; `T.land`, `T.open` and `T.gust` say when they come |
| `TITLE`, `LABELS`, `ROWS`, `AXES`, `LEVELS`, `SHEETS`, `VIEWS` | the drawing: names of rooms, rows of dimensions, the grid, the sheets with roof plan, elevations and section |
| `stageOf(part)` | optional: the stage of a part, when the film tells the work in other steps than the design |
| `LOOKS` | optional: the looks of the design: `soft` and `hard` colour, `pattern`, `variety` between parts, `rough`, `metal`, `ink` in the drawing |
| `TAGS`, `LAYERS` | names of materials, and names in the opened view |
| `SAY`, `WHITE`, `UNSEEN`, `FURNITURE` | other words of the command line, the first stage that stays white until the materials come, and which parts the plan leaves out or shows as furniture |

The numbers in the picture (parts so far, parts of a stage) are counted from the design. In a text, `{parts}`, `{materials}` and `{openings}`
become such counts. Sizes that `say` names are written by hand, so compare them with the design in a test, as the house does.

## A design without walls

A machine or a car has no floor plan. Its `plan` then has an `outline` and empty lists of `walls` and `rooms`, and the story says in
`DRAFT` which views stand on the first sheet. The tool draws them from the edges of the solids and leaves out what is hidden. The
film of the electric SUV, `rattle/electric_suv/film/story.js`, is the example. A story without these words is drawn as before.

| `DRAFT` | |
| --- | --- |
| `size` | how large letters, arrows and gaps are; 1 suits a house, 0.46 a car |
| `shift`, `scale` | moves the first sheet on the paper, and the scale that it names |
| `frame` | how much of the frame of the sheet stays once the parts come, 0.5 without it |
| `views` | one row for each view: its `title`, what the command line `say`s, the directions of the paper `right` and `up`, where it lies `on` the paper, how `tall` it is, the `time` in which it is drawn, the parts of some `stages`, the names of parts that are drawn `alone` as an outline and of those that are `unseen` |
| `middle`, `stay` of a view | the point in space around which the view folds up beside the design, or that it stays on the ground |

Some more words help a small design:

| | |
| --- | --- |
| `SHEETS`: `scale`; `VIEWS`: `zoom` | the scale that a sheet names, and how much larger its view is drawn |
| `ROWS`: `zero` | the command line counts from here |
| `SITE`: `beams` | lamps that throw a beam: `at`, the `way`, a `cone` (cosine of its outer and inner edge), `color` and `power` |
| `SITE`: `rooms`, `floor`, `bulb` | boxes `[west, south, east, north]` that are lit inside in the evening, the height of their floor and of their lamp |
| `SITE`: `names` | where the names beside the opened design begin, as a part of the width; 0.7 without it |
| `SITE`: `haze` | how softly the evening sky ends above the ground; 1 without it |

## Big parts that travel

With `--modules` a film shows no drawing. It moves **modules**, big parts of many solids that stay in one piece: made on the ground, loaded, put up,
taken down. [`src/modules`](src/modules) takes the place of the files with the same names.

```
python3 tools/film/page.py --modules DESIGN.glb PLACE.js STORY.js OUT.html    # several story files are put one after the other
```

Every node of the GLB then also has `module` in its notes, a number, and the file has `kit` beside `plan`:

| `kit` | |
| --- | --- |
| `steps` | names of the steps of the work |
| `trailers` | `name`, `kg`, `top` in mm above the road, and the `module` that is the trailer itself |
| `modules` | `name`, `kind`, `kg`, `size`, `step` and `order` (`null` for what is no part of the design), `trailer` and `crate` that it is in, `lift` (the way from which it can arrive), and `place`: 16 numbers by columns, from its place in the design to the one on its trailer, in mm |

The story has `ABOUT`, `SITE` and `LOOKS` as above, `T` with `end` and, for an evening, `dusk`, `lamps`, `gust`, `dawn`, `off`, and one function:

| `SCRIPT(world)` gives | |
| --- | --- |
| `tracks` | a `Map` from a module to `{ start, legs, build, shows }`. `start` is a place. A leg has `from`, `to`, the `place` where it ends, `arc` (how high it flies), and `lift` with `far`: the last piece of its way. `drive` is `in` or `out` for what rolls; `back` runs a leg the other way round. `build` is `{ from, to, each }`: its parts come one by one, the lower ones first. `shows` lists the times at which it is there |
| `keys` | the camera as in `KEYS`; `tall` in a key says what is different in an upright picture |
| `lines` | words: `from`, `to`, `big` and `small`, which may be functions of the time |
| `names` | names at single modules; `note` is a small line below the words |

`world` has the `modules`, `own` (those of the design in the order of the work), the `trailers`, and makes places: `home()`, `loaded(module)`, `crated(module)`, `lying(module, x, y)`,
`spot(x, y, angle)` and `with(module)`, which goes where that one goes. A module without a track is not in the film.
