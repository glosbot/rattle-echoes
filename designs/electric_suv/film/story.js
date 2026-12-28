// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The film of this car: what comes when, how it comes, what the drawing shows and where one looks from.
// The front axle is at 0, x goes to the rear, y to the right of the driver, z up. Rows of the drawing are millimetres, everything else is metres and seconds. The rest is done by tools/film.

/** What the page is called, and what a screen reader says. */
const ABOUT = {
  title: 'An electric adventure SUV, part by part · RattleEchoes',
  text: 'An electric SUV with five seats: first it is drawn from four sides, then it is put together from {parts} solid parts.',
};

/** When everything happens. */
const T = {
  walls: [0, 0.1], openings: [0, 0.1], blocks: [0, 0.1], labels: [0, 0.1], dimensions: [5.7, 7.5], grid: [5.0, 5.7], sheet: [7.3, 8.0],
  elevation: [9.0, 9.0], sheets: [9.0, 9.9], orbit: [11.0, 12.8], fold: [11.4, 13.0], unfold: [14.8, 15.8], paper: [15.2, 16.2],
  freeze: [36.6, 37.4], real: [38.6, 40.8], tags: [40.6, 43.4], burst: [43.5, 45.2], close: [48.7, 50.3], dusk: [50.5, 52.5], lamps: [51.3, 52.7],
  end: 58,
};

/** Which side of the car a part is on: -1 left, 1 right, 0 in the middle. */
const side = (p, middle = 0.45) => (Math.abs(p.center[1]) < middle ? 0 : Math.sign(p.center[1]));
const rearward = (p) => clamp((p.center[0] + 0.85) / 4.95), forward = (p) => 1 - rearward(p), above = (p) => clamp((p.center[2] - 0.2) / 1.6);
/** Out to the side, or up when a part is in the middle. */
const outside = (far, high, middle) => (p) => [0, side(p, middle) * far, side(p, middle) ? high * 0.3 : high];

/**
 * One row for every stage of the solids, in the order of their numbers.
 * from, to: when. each: how long one part takes. say: the words of the command line. by: from how far away a part comes.
 * order: 0 first, 1 last; or `group`: whole groups one after another by this number. apart: how far it goes in the exploded view.
 */
const STAGES = [
  { title: 'Battery tray', from: 13.0, to: 14.3, each: 0.6, say: 'extrude  tray 1700 × 1360  >  cooling plate', by: () => [0, 0, 0.7], order: above, apart: () => [0, 0, 0.1] },
  { title: 'Battery cells', from: 14.1, to: 16.8, each: 0.45, say: 'pattern  cell 46 × 95  78 in a module, 12 modules', by: () => [0, 0, 0.55], order: (p) => rearward(p) * 1.6 - 0.35 + Math.abs(p.center[1]) * 0.14, apart: () => [0, 0, 0.45] },
  { title: 'Battery lid', from: 16.6, to: 18.2, each: 0.5, say: 'sweep  busbars  >  close  lid', by: () => [0, 0, 0.6], order: (p) => (/lid/.test(p.name) ? 0.9 : /bolt/i.test(p.name) ? 1 : rearward(p) * 0.7), apart: (p) => [0, 0, /lid|bolt/i.test(p.name) ? 1.0 : 0.75] },
  { title: 'Subframes', from: 18.0, to: 19.3, each: 0.6, say: 'sweep  rails  >  subframes', by: () => [0, 0, 0.8], order: (p) => (/bolt/i.test(p.name) ? 0.5 : 0) + rearward(p) * 0.5, apart: () => [0, 0, 1.45] },
  { title: 'Drive units', from: 19.1, to: 21.4, each: 0.55, say: 'revolve  rotor  >  gears 20 : 60, 22 : 74', by: (p) => [0, side(p, 0.05) * 0.5, 0.4], order: (p) => 0.2 + (Math.abs(p.center[1]) - 0.2) * 0.9 + rearward(p) * 0.2, apart: () => [0, 0, 1.45] },
  { title: 'Suspension', from: 21.1, to: 23.0, each: 0.5, say: 'sweep  arms  >  air springs, dampers', by: (p) => [0, side(p, 0.05) * 0.5, 0.35], order: (p) => rearward(p) * 0.4 + above(p) * 0.6, apart: () => [0, 0, 1.45] },
  { title: 'Steering', from: 22.7, to: 23.7, each: 0.5, say: 'sweep  rack, tie rods, column', by: () => [-0.5, 0, 0.3], order: rearward, apart: () => [0, 0, 1.45] },
  { title: 'Brakes', from: 23.4, to: 24.6, each: 0.5, say: 'revolve  disc 372  >  calipers, pads', by: (p) => [0, side(p) * 0.6, 0], order: (p) => clamp(Math.abs(p.center[1]) - 0.4) * 1.2 + rearward(p) * 0.3, apart: (p) => [0, side(p) * 0.35, 1.45] },
  { title: 'Cooling', from: 24.4, to: 25.7, each: 0.5, say: 'sweep  hoses  >  radiator, heat pump', by: () => [-0.4, 0, 0.6], order: rearward, apart: () => [0, 0, 2.0] },
  { title: 'Cables', from: 25.4, to: 26.4, each: 0.5, say: 'sweep  high and low voltage', by: () => [0, 0, 0.6], order: rearward, apart: () => [0, 0, 2.0] },
  { title: 'Wheels', from: 26.1, to: 27.8, each: 0.7, say: 'pattern  tread  >  tyre 864 × 276, 6 nuts', by: (p) => [0, side(p) * 1.1, 0], order: (p) => rearward(p) * 0.5 + (/nut|cap|valve/.test(p.name) ? 0.5 : 0), apart: (p) => [0, side(p) * 0.85, 1.45] },
  { title: 'Body', from: 27.5, to: 30.0, each: 0.6, say: 'sweep  pillars, rails  >  floor, bulkheads', by: () => [0, 0, 1.2], order: (p) => above(p) * 0.8 + rearward(p) * 0.2, apart: () => [0, 0, 2.75] },
  { title: 'Cabin', from: 29.7, to: 31.4, each: 0.5, say: 'loft  dash  >  screens, console, carpets', by: () => [0, 0, 1.1], order: (p) => above(p) * 0.6 + rearward(p) * 0.4, apart: () => [0, 0, 4.0] },
  { title: 'Seats', from: 31.1, to: 32.5, each: 0.5, say: 'fillet  5 seats  >  belts', by: () => [0, 0, 1.2], group: (g) => g.x + g.y * 0.2, apart: () => [0, 0, 4.0] },
  { title: 'Doors', from: 32.2, to: 33.8, each: 0.6, say: 'cut  windows  >  4 doors, tailgate, bonnet', by: (p) => (side(p) ? [0, side(p) * 1.0, 0.1] : [p.center[0] > 2 ? 0.9 : -0.5, 0, 0.4]), group: (g) => g.x + Math.abs(g.y) * 0.1, apart: (p) => (side(p) && p.group % 100 < 3 ? [0, side(p) * 1.25, 2.75] : [p.center[0] > 2 ? 1.1 : -0.9, 0, 2.95]) },
  { title: 'Glass', from: 33.5, to: 34.6, each: 0.55, say: 'offset  skin  >  panes', by: outside(0.8, 0.8, 0.6), order: rearward, apart: (p) => (side(p, 0.55) ? [0, side(p) * 1.6, 2.75] : p.center[2] > 1.7 ? [0, 0, 4.3] : [p.center[0] > 2 ? 1.6 : 0, 0, p.center[0] > 2 ? 4.0 : 4.3]) },
  { title: 'Panels', from: 34.3, to: 36.3, each: 0.6, say: 'loft  skin  >  cut  gaps 4', by: outside(0.8, 0.8), order: (p) => rearward(p) * 0.8 + above(p) * 0.2, apart: (p) => (p.center[2] > 1.6 ? [0, side(p) * 0.25, 4.3] : side(p, 0.5) ? [0, side(p) * 2.0, 2.75] : p.center[0] > 2 ? [1.6, 0, 2.95] : [-1.0, 0, p.name === 'bonnet' ? 3.3 : 2.75]) },
  { title: 'Cladding', from: 35.9, to: 37.0, each: 0.5, say: 'sweep  arches  >  skid plates', by: (p) => (side(p, 0.6) ? [0, side(p) * 0.7, 0] : [p.center[0] > 2 ? 0.7 : -0.7, 0, 0]), order: rearward, apart: (p) => (side(p, 0.6) ? [0, side(p) * 2.3, 2.75] : [p.center[0] > 2 ? 1.9 : -1.4, 0, 2.75]) },
  { title: 'Lamps and trim', from: 36.6, to: 38.0, each: 0.5, say: 'place  lamps, mirrors, handles, wipers', by: (p) => (p.center[2] > 1.6 ? [0, 0, 0.6] : [p.center[0] < 0 ? -0.6 : p.center[0] > 3.6 ? 0.6 : 0, side(p, 0.7) * 0.6, 0]), order: (p) => rearward(p) * 0.6 + above(p) * 0.4, apart: (p) => (p.center[2] > 1.6 ? [0, side(p) * 0.25, 4.45] : p.center[0] < -0.5 ? [-1.4, 0, 2.75] : p.center[0] > 3.6 ? [1.9, 0, 2.95] : side(p, 0.7) ? [0, side(p) * 2.3, 2.75] : [-1.0, 0, 3.4]) },
  { title: 'Ground', from: 37.6, to: 38.5, each: 0.8, say: 'extrude  a piece of ground', way: 'rise', order: () => 0 },
];
/** Parts from this stage on are white until the materials come. */
const WHITE = 14;

/** Other words of the command line. */
const SAY = [
  { t: T.dimensions[0], text: 'DIMENSION  overall 4930 × 2002 × 1818  wheelbase 3060' }, { t: T.orbit[0], text: 'ORBIT  drag to turn, scroll to come closer' }, { t: T.fold[0] + 0.4, text: 'ALIGN  side, front, rear  around the car' },
  { t: T.freeze[0] + 0.5, text: 'LAYER  freeze  dimensions, grid' }, { t: T.real[0], text: 'MATERIAL  {materials} materials  >  realistic' }, { t: T.burst[0], text: 'EXPLODE  by group' }, { t: T.close[0], text: 'EXPLODE  0' },
  { t: T.dusk[0], text: 'SUN  below the horizon' }, { t: T.lamps[0], text: 'LAMP  on' }, { t: T.lamps[1] + 1.2, text: 'EXPORT  electric_suv.step  {parts} solids' },
];

/** Where one looks from: the place in the middle, how wide and how high the piece is that must fit, and the two angles. */
const TOP = { yaw: -90, pitch: 90 };
const KEYS = [
  { t: 0, at: [0.4, -3.1, 0], w: 4.6, h: 2.5, ...TOP }, { t: 1.3, at: [0.9, -3.0, 0], w: 5.2, h: 2.8, ...TOP }, { t: 2.4, at: [2.4, -2.9, 0], w: 5.0, h: 2.8, ...TOP }, { t: 3.5, at: [1.6, -0.6, 0], w: 6.4, h: 3.6, ...TOP },
  { t: 4.7, at: [1.6, -2.0, 0], w: 11.8, h: 6.4, ...TOP }, { t: 6.6, at: [1.6, -1.7, 0], w: 12.2, h: 7.6, ...TOP }, { t: 7.9, at: [2.45, -1.35, 0], w: 14.4, h: 10.3, ...TOP }, { t: 8.8, at: [2.45, -1.35, 0], w: 14.4, h: 10.3, ...TOP },
  { t: 10.3, at: [17.2, -6.9, 0], w: 44.8, h: 21.6, ...TOP }, { t: 11.1, at: [17.0, -6.8, 0], w: 44.4, h: 21.4, ...TOP }, { t: 12.9, at: [1.6, 0, 0.5], w: 7.6, h: 4.3, yaw: -122, pitch: 34 },
  { t: 14.6, at: [1.55, 0, 0.3], w: 4.4, h: 2.4, yaw: -116, pitch: 40 }, { t: 16.6, at: [1.5, 0, 0.35], w: 3.6, h: 2.0, yaw: -110, pitch: 42 }, { t: 18.4, at: [1.5, 0, 0.45], w: 5.4, h: 2.7, yaw: -118, pitch: 34 },
  { t: 20.4, at: [0.45, 0, 0.62], w: 3.4, h: 1.85, yaw: -132, pitch: 21 }, { t: 22.6, at: [0.5, 0, 0.72], w: 3.6, h: 1.95, yaw: -141, pitch: 15 }, { t: 24.8, at: [0.9, 0, 0.75], w: 4.6, h: 2.4, yaw: -136, pitch: 19 },
  { t: 27.2, at: [1.6, 0, 0.6], w: 6.2, h: 3.0, yaw: -126, pitch: 22 }, { t: 29.8, at: [1.7, 0, 0.9], w: 6.0, h: 3.1, yaw: -118, pitch: 24 }, { t: 31.8, at: [1.9, 0, 0.95], w: 4.6, h: 2.5, yaw: -110, pitch: 36 },
  { t: 34, at: [1.7, 0, 0.95], w: 6.4, h: 3.3, yaw: -122, pitch: 20 }, { t: 37, at: [1.6, 0, 0.9], w: 6.4, h: 3.1, yaw: -138, pitch: 11 }, { t: 38.8, at: [1.6, 0, 0.9], w: 6.4, h: 3.0, yaw: -142, pitch: 8 },
  { t: 41, at: [1.6, 0, 0.9], w: 6.0, h: 2.8, yaw: -130, pitch: 6 }, { t: 43.4, at: [1.6, 0, 0.9], w: 5.8, h: 2.7, yaw: -116, pitch: 7 }, { t: 45.4, at: [1.6, 0, 3.02], w: 9.6, h: 6.9, yaw: -124, pitch: 17 },
  { t: 48.7, at: [1.6, 0, 3.02], w: 9.6, h: 6.9, yaw: -142, pitch: 19 }, { t: 50.5, at: [1.6, 0, 1.0], w: 6.6, h: 3.1, yaw: -128, pitch: 8 }, { t: 52.8, at: [0.9, 0, 0.8], w: 6.2, h: 3.3, yaw: -132, pitch: 7 },
  { t: 58, at: [0.3, 0, 0.75], w: 5.8, h: 3.3, yaw: -153, pitch: 7 },
];

/** Light and ground: what the shadows must cover (closed, apart), the round piece of ground and its stage, the cabin as a room with a lamp, and the light of the headlights. */
const SITE = {
  middle: [1.6, 0, 1.2], reach: [6.5, 9], ground: { center: [1.6, 0], clear: 3.4, reach: 7.6, stage: 19 }, haze: 9, names: 0.77, wipe: [-4.5, 6.5], height: 1.7, floor: 0.4, bulb: 1.55, rooms: [[0.9, -0.76, 3.9, 0.76]],
  beams: [-1, 1].flatMap((n) => [{ at: [-0.86, n * 0.71, 0.9], way: [-1, n * 0.06, -0.3], color: [1, 0.93, 0.8], power: 26, cone: [0.72, 0.99] }, { at: [4.1, n * 0.85, 0.85], way: [1, 0, -0.35], color: [1, 0.1, 0.06], power: 1.2, cone: [0.3, 0.9] }]),
};

/** The drawing: everything on the paper is smaller than for a house of 14 m. The four views are drawn from the edges of the parts and then stand up around the car. */
const HIDDEN = { stages: [10, 18], alone: /^tyre$/, unseen: /^(bolt|nut|wheel nut)/ };
const DRAFT = {
  size: 0.46, shift: [-1.46, -2.53], scale: 'SCALE 1:40', frame: 0,
  views: [
    { ...HIDDEN, title: 'LEFT', say: 'PROJECT  left side  hidden lines off', on: [1.6, -3.0], tall: 1.8, time: [0.3, 3.1], right: [1, 0, 0], up: [0, 0, 1], middle: [1.6, -1.75, 0.9] },
    { ...HIDDEN, title: 'TOP', say: 'PROJECT  top', on: [1.6, 0], tall: 1.97, time: [2.2, 4.4], right: [1, 0, 0], up: [0, 1, 0], middle: [1.6, 0, 0], stay: true },
    { ...HIDDEN, title: 'FRONT', say: 'PROJECT  front', on: [-2.95, -3.0], tall: 1.8, time: [3.7, 4.0], right: [0, -1, 0], up: [0, 0, 1], middle: [-1.6, 0, 0.9] },
    { ...HIDDEN, title: 'REAR', say: 'PROJECT  rear', on: [6.2, -3.0], tall: 1.8, time: [4.2, 5.8], right: [0, 1, 0], up: [0, 0, 1], middle: [4.85, 0, 0.9] },
  ],
};
const TITLE = ['ELECTRIC SUV', '5 SEATS  4 X 4', 'RATTLEECHOES'];
const LABELS = {}, UNSEEN = /./, FURNITURE = [];
const ROWS = [
  { flat: true, at: 1.45, from: 1.05, stops: [-850, 690, 2390, 4080] }, { flat: true, at: -4.55, from: -4.3, stops: [-850, 0, 3060, 4080] }, { flat: true, at: -4.95, from: -4.7, stops: [-850, 4080] },
  { flat: false, at: 4.6, from: 4.2, stops: [-1001, 1001] }, { flat: false, at: -1.35, from: -1.0, zero: -3900, stops: [-3900, -3624, -2666, -2082] }, { flat: false, at: 4.6, from: 4.2, zero: -3900, stops: [-3900, -2082] },
  { flat: true, at: -4.55, from: -4.3, zero: -3790, stops: [-3790, -2110] }, { flat: true, at: -4.55, from: -4.3, zero: 5360, stops: [5360, 7040] },
];
/** The lines of the grid: both axles, and the middle of the car. */
const AXES = { x: [['1', 0], ['2', 3.06]], y: [['A', 0]], alongX: [-1.7, 5.0], alongY: [-5.35, 1.9] };
const LEVELS = [];
const SHEETS = [
  { code: 'V-101', title: 'FOUR VIEWS' }, { code: 'V-201', title: 'BATTERY', scale: 'SCALE 1:10' }, { code: 'V-202', title: 'CHASSIS', scale: 'SCALE 1:20' }, { code: 'V-301', title: 'BODY', scale: 'SCALE 1:20' }, { code: 'V-302', title: 'CABIN', scale: 'SCALE 1:20' }, { code: 'V-401', title: 'SECTION', scale: 'SCALE 1:20' },
];
/** Drawings that are made from the solids: where one looks from, how much of the car, and on which sheet. */
const VIEWS = [
  { title: 'BATTERY FROM ABOVE', sheet: 1, on: [3.1, 1.2], zoom: 4, wide: 2.6, tall: 1.6, right: [1, 0, 0], up: [0, 1, 0], middle: [1.55, 0, 0], stages: [0, 1] },
  { title: 'CHASSIS FROM ABOVE', sheet: 2, on: [3.1, 1.2], zoom: 2, wide: 5.6, tall: 2.6, right: [1, 0, 0], up: [0, 1, 0], middle: [1.6, 0, 0], stages: [2, 10] },
  { title: 'BODY AND DOORS FROM THE LEFT', sheet: 3, on: [3.1, 1.2], zoom: 2, wide: 5.6, tall: 2.6, right: [1, 0, 0], up: [0, 0, 1], middle: [1.6, -1.2, 1.0], stages: [11, 14] },
  { title: 'CABIN FROM ABOVE', sheet: 4, on: [3.1, 1.2], zoom: 2, wide: 5.6, tall: 2.6, right: [1, 0, 0], up: [0, 1, 0], middle: [1.6, 0, 0], stages: [12, 13] },
  { title: 'SECTION THROUGH THE DRIVER', sheet: 5, on: [3.1, 1.2], zoom: 2, wide: 5.6, tall: 2.6, right: [1, 0, 0], up: [0, 0, 1], middle: [1.6, -0.39, 1.0], stages: [0, 18], cut: true },
];

/** Names of materials: the part of this stage and name that is nearest to a place; side: 1 to the right, -1 to the left; lift: how far up the words stand, wide and tall picture. */
const TAGS = [
  { stage: 16, name: 'bonnet', at: [-0.3, 0, 1], text: 'Mineral green paint', side: -1, lift: [-170, -260] }, { stage: 15, name: 'windscreen', at: [0.8, 0, 1.4], text: 'Laminated glass', side: -1, lift: [-150, -330] },
  { stage: 18, name: 'roof rail', at: [2.2, -0.7, 1.8], text: 'Dark titanium rails', side: 1, lift: [-120, -220] }, { stage: 10, name: 'tyre', at: [3.06, -0.9, 0.4], text: 'All-terrain tyres', side: 1, lift: [60, 160] },
  { stage: 17, name: 'sill cladding', at: [1.6, -0.9, 0.4], text: 'Dark cladding', side: -1, lift: [110, 260] },
];
/** Names in the exploded view: the stages that count, and the height of the line. */
const LAYERS = [
  { text: 'Panels, glass and trim', stages: [15, 16, 17, 18], height: 6.0 }, { text: 'Cabin and seats', stages: [12, 13], height: 4.85 }, { text: 'Body and doors', stages: [11, 14], height: 3.75 }, { text: 'Cooling and cables', stages: [8, 9], height: 2.7 },
  { text: 'Drive units, suspension, wheels', stages: [3, 4, 5, 6, 7, 10], height: 1.95 }, { text: 'Lid and electronics of the battery', stages: [2], height: 1.25 }, { text: 'Battery cells', stages: [1], height: 0.8 }, { text: 'Battery tray', stages: [0], height: 0.36 },
];
