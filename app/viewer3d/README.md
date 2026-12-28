# The 3D viewer

Shows the parts of an assembly in a page, on three.js, without a build step. It knows parts, not documents: it asks no server for anything but the scene that it is given. Millimetres, right-handed, Z up, angles in degrees. Matrices are 16 numbers, row by row.

```js
import { Viewer3D } from './viewer3d/viewer3d.js';

const v = new Viewer3D(element, { measure });  // element: any box with a size; the styles are in viewer3d.css
await v.loadGLB('scene.glb');                  // a scene in one file; or v.addObject({ id, positions, matrix, material })
v.setLooks(looks);                             // how each material looks, by its name in the scene
v.on('select', ({ ids }) => {});               // also: measure, hover, open, view, load
v.dispose();
```

| To | Call |
| --- | --- |
| Look around | `setView`, `fit`, `setDisplay`, `rested`, `screenshot` |
| Choose | `setTool`, `select`, `setHover`, `at`, `info` |
| Look at one part closely | `setFocus` |
| Show a part of it | `setVisible`, `isolate`, `setOpacity`, `setGhost`, `setHighlight`, `setSection`, `setExplode`, `showNames` |
| Move parts | `setPose`, `getMoves`, `setMoves` |
| Compare two builds | `loadGLB(url, { layer: 'other' })`, `setLayer`, `removeLayer` |
| Show thousands of parts | `loadGLB(url, { joined: true })`: parts with the same name, material and extras are one. `joined: 'module'`: those of one material with the same extra `module` are, so that `setMoves` can move each module |
| Show only some of its parts | `loadGLB(url, { only: (extras) => extras.module === 7 })` |
| Know what is shown | `getState` |

Each call is described where it is defined, in `viewer3d.js`.

**The realistic view** is the first one. `room` is where the light comes from, a function of the direction and no picture file. While something moves there is one lamp with one soft shadow, and the light of the room from all sides. When nothing moves, `rest` puts 96 pictures together, each lit from two other places of the room with their shadows; that takes 1.7 s, and `await v.rested()` waits for it. The technical view, with edges and grid, is `setDisplay({ mode: 'shaded-edges' })`. The realistic view draws no edges but those of parts that one sees sharply through, as glass and clear acrylic: a grey outline (`rim`) that changes only what is lighter, or a thin sheet could not be seen on the light ground. On the dark ground its own shine shows it.

**Black parts.** On a dark ground they would be as bright as what is behind them. So `backdrop` puts a soft light behind the middle of the picture, as strong as the black parts need that are to be seen; grey and white ones are seen better without it. It changes softly when parts are hidden or looked at. In the technical view the edges of a black part are pale, on a light ground too.

**See-through parts** are drawn from the back to the front in an order that `order` finds from their boxes. Ghosts (`setGhost`, and all others around the parts of `setFocus`) are drawn as if they were solid and mixed in as one picture, so any number of them stays readable.

**Pulled apart** (`setExplode`). `blocks` looks from points on every part along the ways on which it could leave, and says which parts stop it. `takeoff` takes the assembly apart with that, always the part with the shortest way out first. `explode` makes the paths: first each part goes out on its way, then all spread until, seen from the corner, none lies on another (`sheet` knows that picture); when the parts are seen larger that way, the end of the stack goes beside its beginning. This depends on the shape of the picture between the names, so after a change of it the paths are found again when the parts are together. `apart` moves the parts, and the camera along with them. It makes the perspective flat on the way (`deep` in `navigation`), as `sheet` counts on parallel lines of sight: with the usual angle a lid would cover the screws under it at the end of a tall stack. The paths take up to a second or two to find, so that is begun after the first picture, in small pieces while nothing else is to do. Parts that go into each other, as a pressed insert does, are pulled out as if the overlap were not there.

**Names at the parts** (`names`) stand in two columns beside them, which `columns` fills so that none lies on another. Copies that go the same way share one name with their number. A name that is too long has dots in its middle, as the ends tell alike names from each other. Where there is no room for all, the smallest parts have none; in a picture less than 800 px wide with more than 16 names only the large parts have one, 8 to 16, which leaves more of the picture to the parts. Any other part gets its name beside it when it is pointed at, also from the page with `setHover`, and the bar says how many these are. `showNames(false)` puts them away.

**The toolbar** (`toolbar`). A button has a picture (`dom`), and its name appears at once on pointing at it and while the keyboard is on it (`hint`, from `data-hint`; there is no `title`, so nothing says it twice). See-through, exploded and section have a word beside the picture where the viewer is wider than 640 px. Up to 480 px all tools share one line over the whole width, larger for a finger, and the panel of a tool is no wider than the picture. What is on or off by itself, as the grid or the perspective, is in the menus. The see-through button changes nothing: it sends `ask` with `{ what: 'see-through' }`, as the page keeps which parts are see-through, and it is there only when somebody listens. It is pressed while the chosen parts, or all when none is chosen, are see-through, and does nothing while a part is looked at closely; its hint says so.

**A picture for a file.** `screenshot({ clear: true })` draws it before black and before grey, and `matte` finds from both what is clear, so glass, soft edges and the shadow lie on a page of any brightness. With `view: 'iso'` all visible parts fill it, whatever the viewer shows.

**Looks.** Layers, grain, plies, cloth, strokes and absorption are computed from their size in mm; there are no picture files. The viewer guesses nothing: what a look does not state is not drawn, and `getState().unfinished` says which look lacks what. A look belongs to a part, or to single faces of it when the scene says so.

**Values.** `info` gives what the scene states about a face or an edge. Between two picks the page's `measure` is asked. Without either, the display mesh is measured and the label says "from the mesh".

**Files.** One job each, named after it; the first lines of a file say which. A picture is made in this order: `dress` gives the parts their materials (`materials`, `skin`, `relief`; `studio` is what polished metals mirror), `cutter` cuts them, `picture` tells `stage` what to draw, which does it with (`backdrop`, `light`, `floor`, `clear`, `occlusion`, `compare`, `marks`, `rest`), `measure` and `corner` write over it.

**The section.** `cutter` finds the outline of the cut through each part, and `cutface` fills it. In a large assembly the filling takes longer than all the rest of a picture, so while the plane is dragged the graphics card finds the inside of the parts instead, by counting their faces along the line of sight. That is the same picture. The real cut faces come when the plane rests. When its bar opens the view stays, as one looks at the place that is cut. When it closes, parts that were fitted beside it are fitted again; a view that the user chose stays.

**Large designs.** `scene` reads the file, `part` keeps one body and `folds` finds its edges and faces: about 1 s for 300,000 triangles. That happens before the first picture and the page waits for it. `bvh`, the search for what is under the mouse, is made after the picture while nothing else is to do. Only measuring needs to know which triangles are facets of a round, so that is found at the first measurement. Bodies that the scene gives one mesh share it.

**Checks.** It is checked against known values in the browsers of Chrome and Safari, where it was made. Those checks are not here yet.
