// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The film of this house: what comes when, how it comes, what the drawing shows and where one looks from.
// Lengths of the plan are millimetres, everything else is metres and seconds. The rest is done by tools/film.

/** What the page is called, and what a screen reader says. */
const ABOUT = {
  title: 'A house, part by part · RattleEchoes',
  text: 'A house with two bedrooms and two baths: first its plan is drawn, then it is put together from {parts} solid parts.',
};

/** When everything happens. */
const T = {
  walls: [0.4, 2.7], openings: [2.6, 4.5], blocks: [4.3, 6.3], labels: [6.1, 7.3], dimensions: [7.1, 8.9], grid: [8.3, 9.0], sheet: [8.9, 9.6],
  elevation: [10.1, 11.4], sheets: [11.5, 12.3], orbit: [13.2, 15.0], fold: [13.7, 15.2], unfold: [17.2, 18.2], paper: [16.6, 17.6],
  freeze: [40.6, 41.4], real: [42.2, 44.4], tags: [44.2, 46.9], burst: [47.0, 48.7], close: [51.4, 53.0], dusk: [53.2, 55.2], lamps: [54.0, 56.0],
  end: 61,
};

const east = (p) => clamp(p.center[0] / 14), diagonal = (p) => clamp((p.center[0] + p.center[1]) / 22), above = (p, low, high) => clamp((p.center[2] - low) / (high - low));
const outside = (far, high) => (p) => [p.side.out[0] * far, p.side.out[1] * far, high];

/**
 * One row for every stage of the solids, in the order of their numbers.
 * from, to: when. each: how long one part takes. say: the words of the command line.
 * way: `rise` out of the ground, `grow` in place, `wall` built lying down and raised, `crane` a whole group with a turn, `sprout` a whole group, `come` from `by` away.
 * late: how many seconds a part of a wall comes after the others. order: 0 first, 1 last; or `group`: whole groups one after another by this number. apart: how far it goes in the exploded view.
 */
const STAGES = [
  { title: 'Footings', from: 15.2, to: 16.3, each: 0.7, say: 'extrude  footing 450 × 200  stem wall to +0', way: 'rise', order: (p) => (p.name === 'Footing' ? 0 : 0.4) + p.side.along * 0.6, apart: () => [0, 0, 1.5] },
  { title: 'Pipes', from: 16.1, to: 17.2, each: 0.5, say: 'pipe  drains, hot and cold water', way: 'grow', order: (p) => east(p) * 0.8 + (p.name.includes('main') ? 0 : 0.2), apart: () => [0, 0, 2.1] },
  { title: 'Slab', from: 17.0, to: 17.9, each: 0.8, say: 'extrude  gravel 150  >  slab 100', way: 'rise', order: (p) => (p.name === 'Gravel' ? 0 : 1), apart: () => [0, 0, 3.0] },
  { title: 'Wall frame', from: 17.7, to: 22.3, each: 0.35, say: 'extrude  stud 38 × 140, 38 × 89  every 406', way: 'wall', late: (p) => (p.name === 'Stud' ? 0.12 : 0), apart: () => [0, 0, 5.7] },
  { title: 'Wiring', from: 22.1, to: 23.1, each: 0.4, say: 'sweep  cable 10  through the studs', by: () => [0, 0, 1.5], order: east, apart: () => [0, 0, 5.7] },
  { title: 'Insulation', from: 22.5, to: 23.6, each: 0.45, say: 'fill  every bay between two studs', by: () => [0, 0, 1.5], order: diagonal, apart: () => [0, 0, 5.7] },
  { title: 'Plasterboard', from: 23.3, to: 24.6, each: 0.5, say: 'cut  openings out of 12.5 board', by: () => [0, 0, 1.5], order: diagonal, apart: () => [0, 0, 5.7] },
  { title: 'Floors', from: 24.4, to: 25.8, each: 0.5, say: 'pattern  oak boards, tiles  every row shifted', by: () => [0.9, 0, 0.8], order: (p) => ((14 - p.center[0]) * 0.8 + (p.center[1] + 1.6) * 0.4) / 15, apart: () => [0, 0, 4.0] },
  { title: 'Windows and doors', from: 25.5, to: 27.2, each: 0.6, say: 'place  {openings} openings  frame, sash, glass, casing', by: outside(1.6, 0.9), group: (g) => g.x + g.y * 0.35, apart: (p) => outside(p.side.far < 0.3 && p.group !== 90 ? 1.1 : 0, 5.7)(p) },
  { title: 'Kitchen and baths', from: 26.9, to: 29.0, each: 0.6, say: 'fillet  bath tub  shell  basin', by: () => [0, 0, 1.7], small: 0.3, group: (g) => g.x + g.y * 0.35, apart: () => [0, 0, 4.0] },
  { title: 'Furniture', from: 28.6, to: 31.2, each: 0.6, say: 'fillet  cushions  place  furniture', by: () => [0, 0, 1.7], small: 0.3, group: (g) => g.x + g.y * 0.35, apart: () => [0, 0, 4.0] },
  { title: 'Sheathing', from: 31.0, to: 32.0, each: 0.5, say: 'cut  openings out of 12 board', by: (p) => outside(1.3, p.center[2] > 2.85 ? 0.9 : 0.25)(p), order: (p) => (p.name === 'Gable board' ? 0.8 + p.center[2] * 0.03 : p.side.along * 0.8), apart: (p) => (p.center[2] > 2.85 ? outside(0.7, 11.4) : outside(1.0, 5.7))(p) },
  { title: 'Ceiling', from: 31.6, to: 32.4, each: 0.5, say: 'extrude  ceiling 12.5', by: () => [0, 0, 1.5], order: diagonal, apart: () => [0, 0, 9.9] },
  { title: 'Roof frame', from: 32.2, to: 35.2, each: 0.75, say: 'pattern  roof truss  pitch 2 : 3  every 600', way: 'crane', by: () => [1.2, 0, 4.2], group: (g) => (g.group >= 50 ? 100 : g.group >= 40 ? 50 : 0) + g.x, apart: (p) => [0, 0, p.group >= 50 ? 9.4 : 10.9] },
  { title: 'Roof deck', from: 34.9, to: 36.1, each: 0.5, say: 'move  roof board  onto the chords', by: () => [0.6, 0, 1.8], order: (p) => above(p, 2.8, 5.7) * 0.6 + east(p) * 0.4, apart: () => [0, 0, 12.9] },
  { title: 'Membrane', from: 35.9, to: 36.8, each: 0.5, say: 'lay  membrane  from the eaves up', by: () => [1.6, 0, 0.5], order: (p) => above(p, 2.8, 5.7) * 0.7 + east(p) * 0.3, apart: () => [0, 0, 14.0] },
  { title: 'Shingles', from: 36.6, to: 39.0, each: 0.4, say: 'pattern  shingles  course by course', by: (p) => [0, p.center[1] > 4 ? 0.5 : -0.5, 0.75], order: (p) => (p.name === 'Ridge cap' ? 0.85 + east(p) * 0.15 : above(p, 2.75, 5.7) * 0.76 + east(p) * 0.07), apart: () => [0, 0, 15.1] },
  { title: 'Siding and trim', from: 38.0, to: 40.0, each: 0.5, say: 'pattern  lap siding, cedar boards  cut  gable', by: (p) => outside(1.3, p.center[2] > 2.85 ? 0.9 : 0.25)(p), order: (p) => (p.name === 'Siding' ? p.side.along * 0.6 : p.name === 'Gable siding' ? 0.45 + above(p, 3, 5.7) * 0.3 : 0.7 + p.side.along * 0.3), apart: (p) => (p.center[2] > 2.85 && p.name !== 'Corner board' ? outside(1.33, 11.4) : outside(1.9, 5.7))(p) },
  { title: 'Stone', from: 39.0, to: 40.7, each: 0.45, say: 'split  stone base  cap  chimney', by: outside(0.7, 0.5), order: (p) => (p.name === 'Mortar' ? 0 : 0.1 + above(p, -0.2, 6.4) * 0.5 + p.side.along * 0.35), apart: (p) => (p.group === 6 || p.center[2] > 1.2 ? [0, 0, 4.0] : outside(2.6, 5.7)(p)) },
  { title: 'Porch', from: 40.0, to: 41.2, each: 0.55, say: 'extrude  posts, beam  pattern  boards', by: () => [0, -0.6, 1.1], order: (p) => above(p, -0.4, 3.1) * 0.7 + clamp((p.center[0] - 4.6) / 5) * 0.3, apart: () => [0, -1.6, 3.4] },
  { title: 'Ground', from: 40.9, to: 42.0, each: 0.9, say: 'extrude  lawn, path, terrace', by: (p) => [0, 0, /Lawn|Soil/.test(p.name) ? 0 : 0.7], order: (p) => (/Lawn|Soil/.test(p.name) ? 0 : 0.2 + clamp((p.center[1] + 8.5) / 20) * 0.8) },
  { title: 'Plants', from: 41.5, to: 42.4, each: 0.8, say: 'grow  trees and shrubs', way: 'sprout', order: (p) => chance(p.group) },
];
/** Parts from this stage on are white until the materials come. */
const WHITE = 16;

/** Other words of the command line. */
const SAY = [
  { t: T.orbit[0], text: 'ORBIT  drag to turn, scroll to come closer' }, { t: T.fold[0] + 0.4, text: 'ALIGN  A-201, A-202  to the walls' }, { t: T.freeze[0], text: 'LAYER  freeze  dimensions, grid, sheets' },
  { t: T.real[0], text: 'MATERIAL  {materials} materials  >  realistic' }, { t: T.burst[0], text: 'EXPLODE  by trade' }, { t: T.close[0], text: 'EXPLODE  0' }, { t: T.dusk[0], text: 'SUN  below the horizon' },
  { t: T.lamps[0], text: 'LAMP  on, room by room' }, { t: T.lamps[1] + 1.2, text: 'EXPORT  house.step  {parts} solids' },
];

/** Where one looks from: the place in the middle, how wide and how high the piece is that must fit, and the two angles. */
const TOP = { yaw: -90, pitch: 90 };
const KEYS = [
  { t: 0, at: [2.6, -0.4, 0], w: 8.5, h: 5, ...TOP }, { t: 1.2, at: [8.2, 2.6, 0], w: 13, h: 7.5, ...TOP }, { t: 2.6, at: [7, 3.3, 0], w: 17.5, h: 11, ...TOP },
  { t: 3.3, at: [2.7, 0.2, 0], w: 8, h: 5, ...TOP }, { t: 4.4, at: [10.2, 5.3, 0], w: 9.5, h: 6, ...TOP }, { t: 5.4, at: [6.4, 3.6, 0], w: 11, h: 7, ...TOP },
  { t: 6.4, at: [8.6, 3.2, 0], w: 12, h: 8.6, ...TOP }, { t: 7.6, at: [7, 3, 0], w: 18, h: 14, ...TOP }, { t: 9.4, at: [8.5, 2.6, 0], w: 32, h: 22.6, ...TOP },
  { t: 9.9, at: [8.5, 2.2, 0], w: 32, h: 22.6, ...TOP }, { t: 10.7, at: [7.2, -16.4, 0], w: 25, h: 10, ...TOP }, { t: 11.5, at: [8.4, -20.6, 0], w: 30, h: 19, ...TOP },
  { t: 12.7, at: [40.4, -9.4, 0], w: 97, h: 46.5, ...TOP }, { t: 13.3, at: [40, -9, 0], w: 96, h: 46, ...TOP }, { t: 15.1, at: [7, 3, 1.2], w: 24, h: 13.5, yaw: -58, pitch: 36 },
  { t: 17.4, at: [7, 3, 0], w: 21, h: 11.4, yaw: -48, pitch: 42 }, { t: 20, at: [7, 3, 0.8], w: 20, h: 12, yaw: -40, pitch: 37 }, { t: 22.6, at: [7, 3.1, 0.8], w: 19, h: 11.4, yaw: -34, pitch: 42 },
  { t: 25.2, at: [7.2, 3.2, 0.6], w: 17, h: 10.4, yaw: -42, pitch: 52 }, { t: 28, at: [7.2, 3.4, 0.4], w: 16.2, h: 10.4, yaw: -56, pitch: 55 }, { t: 30.8, at: [7.2, 3.2, 0.6], w: 17.4, h: 11, yaw: -70, pitch: 53 },
  { t: 33, at: [7, 3.2, 2.2], w: 20.5, h: 11.4, yaw: -62, pitch: 30 }, { t: 36, at: [7, 3.2, 2.3], w: 20, h: 11.4, yaw: -46, pitch: 32 }, { t: 39, at: [7.2, 2.8, 2.2], w: 19.5, h: 10.4, yaw: -58, pitch: 22 },
  { t: 42, at: [7.2, 2.4, 2.0], w: 23, h: 10.8, yaw: -72, pitch: 12 }, { t: 44.4, at: [7.1, 2.2, 2.9], w: 20.5, h: 9.4, yaw: -80, pitch: 4.5 }, { t: 46.9, at: [7.2, 2.2, 2.9], w: 19.4, h: 9, yaw: -66, pitch: 4 },
  { t: 48.9, at: [7, 3.2, 9.7], w: 20.5, h: 23, yaw: -54, pitch: 17 }, { t: 51.4, at: [7, 3.2, 9.7], w: 20.5, h: 23, yaw: -38, pitch: 19 }, { t: 53.2, at: [7.1, 2.4, 2.8], w: 20.5, h: 9.8, yaw: -54, pitch: 7 },
  { t: 55.6, at: [7.0, 2.2, 3.0], w: 19.6, h: 9.2, yaw: -68, pitch: 3.5 }, { t: 61, at: [7.0, 2.0, 3.0], w: 18.2, h: 8.6, yaw: -106, pitch: 2.5 },
];

/** Light and ground: what the shadows must cover (closed, apart), the round piece of ground and its stage, the inner height, which parts are lamps outside, and how far back they shine. */
const SITE = { middle: [7, 3, 3], reach: [17.5, 23], ground: { center: [7, 2.5], clear: 9.6, reach: 26, stage: 20 }, wipe: [-10, 22], height: 2.9, front: 0.05, lamp: (p) => p.stage === 19 && p.name === 'Lamp' };

/** The drawing. Numbers in LABELS, ROWS: millimetres. */
const TITLE = ['HOUSE 14 × 9.6 M', '2 BED  2 BATH', 'RATTLEECHOES'];
const LABELS = {
  'GREAT ROOM': { at: [5620, 4020], size: 0.19 }, 'PRIMARY BEDROOM': { at: [11450, 4640], size: 0.17 }, 'PRIMARY BATH': { at: [12730, 2060], size: 0.12, lines: ['PRIMARY', 'BATH'] },
  'BEDROOM 2': { at: [2650, 1400], size: 0.2 }, 'BATH 2': { at: [1500, 3560], size: 0.18 }, HALL: { at: [3960, 3280], size: 0.15 }, CLOSET: { size: 0.17 }, 'W.I.C.': { size: 0.17 },
};
/** Parts that would only make the plan unclear. */
const UNSEEN = /Handle|Knob|Book|Clothes|Lamp|Box|Faucet|Log|Picture|Hook|Wall tiles|Wall cabinet|Shelf|foot|leg|Leg|Drawer|front|door|panel|window|Mantel|Television|Hood|Mirror|lid|Bed foot|Burner|Screen|Plinth|Side/;
const FURNITURE = [9, 10];
const ROWS = [
  { flat: true, at: -3.1, from: -1.75, stops: [0, 1300, 3300, 4600, 5900, 6850, 7300, 9100, 10200, 11000, 12350, 13150, 14000] },
  { flat: true, at: -3.9, from: -3.2, stops: [0, 4600, 14000] }, { flat: true, at: -4.7, from: -4, stops: [0, 14000] },
  { flat: false, at: -1.5, from: -0.15, stops: [-1600, -700, 700, 3300, 4100, 8000] }, { flat: false, at: -2.3, from: -1.6, stops: [-1600, 0, 8000] }, { flat: false, at: -3.1, from: -2.4, stops: [-1600, 8000] },
  { flat: true, at: 9.5, from: 8.15, stops: [0, 1000, 2000, 3200, 4050, 5600, 6900, 7700, 9300, 10900, 12700, 14000] }, { flat: true, at: 10.3, from: 9.6, stops: [0, 4549, 9614, 14000] },
  { flat: false, at: 15.5, from: 14.15, stops: [0, 1500, 2300, 5000, 6800, 8000] }, { flat: false, at: 16.3, from: 15.6, stops: [0, 3800, 8000] },
];
/** The lines of the grid: name and place, along x and along y, and how far they go. */
const AXES = { x: [['1', 0], ['2', 4.6], ['3', 9.614], ['4', 14]], y: [['A', -1.6], ['B', 0], ['C', 3.845], ['D', 8]], alongX: [-4.4, 17.4], alongY: [-5.7, 11.4] };
const LEVELS = [[-0.15, 'GROUND'], [0, 'FLOOR'], [2.9, 'PLATE'], [5.72, 'RIDGE']];
const SHEETS = [
  { code: 'A-101', title: 'FLOOR PLAN' }, { code: 'A-102', title: 'ROOF PLAN' }, { code: 'A-103', title: 'TRUSS LAYOUT' },
  { code: 'A-201', title: 'FRONT AND REAR' }, { code: 'A-202', title: 'LEFT AND RIGHT' }, { code: 'A-301', title: 'SECTION' },
];
/** Drawings that are made from the solids: where one looks from, how much of the house, and on which sheet. The first upright one is shown alone first. */
const VIEWS = [
  { title: 'ROOF PLAN', sheet: 1, on: [6.8, 3], wide: 24, tall: 17, right: [1, 0, 0], up: [0, 1, 0], middle: [7, 3.2, 0], stages: [14, 19], also: [18] },
  { title: 'TRUSS LAYOUT', sheet: 2, on: [6.8, 3], wide: 24, tall: 17, right: [1, 0, 0], up: [0, 1, 0], middle: [7, 3.2, 0], stages: [13, 13], also: [3] },
  { title: 'FRONT', first: true, sheet: 3, on: [7.4, 8], wide: 20, tall: 8.4, low: -1.2, upright: true, right: [1, 0, 0], up: [0, 0, 1], middle: [7, -2.4, 3], stages: [1, 19] },
  { title: 'REAR', sheet: 3, on: [7.4, -2.6], wide: 20, tall: 8.4, low: -1.2, upright: true, right: [-1, 0, 0], up: [0, 0, 1], middle: [7, 8.8, 3], stages: [1, 19] },
  { title: 'LEFT', sheet: 4, on: [7.4, 8], wide: 16, tall: 8.4, low: -1.2, upright: true, right: [0, -1, 0], up: [0, 0, 1], middle: [-0.8, 3.2, 3], stages: [1, 19] },
  { title: 'RIGHT', sheet: 4, on: [7.4, -2.6], wide: 16, tall: 8.4, low: -1.2, upright: true, right: [0, 1, 0], up: [0, 0, 1], middle: [14.8, 3.2, 3], stages: [1, 19] },
  { title: 'SECTION THROUGH THE GREAT ROOM', sheet: 5, on: [7, 3], wide: 18, tall: 9.45, low: -1.7, upright: true, right: [0, -1, 0], up: [0, 0, 1], middle: [7.75, 3.2, 3], stages: [0, 19], cut: true },
];

/** Names of materials: the part of this stage and name that is nearest to a place; side: 1 to the right, -1 to the left; lift: how far up the words stand, wide and tall picture. */
const TAGS = [
  { stage: 16, name: 'Shingles', at: [10.8, 1.4, 4], text: 'Asphalt shingles', side: 1, lift: [-150, -250] }, { stage: 17, name: 'Gable siding', at: [2.9, -1.6, 3.9], text: 'Cedar gable', side: -1, lift: [-120, -190] },
  { stage: 17, name: 'Siding', at: [11.6, 0, 2.2], text: 'Lap siding', side: 1, lift: [-70, 250] }, { stage: 18, name: 'Stone', at: [13.6, 0, 0.3], text: 'Natural stone', side: 1, lift: [-46, 90] },
  { stage: 19, name: 'Post', at: [4.9, -1.5, 1.6], text: 'Cedar posts', side: -1, lift: [225, 200] },
];
/** Names in the exploded view: the stages that count, and the height of the line. */
const LAYERS = [
  { text: 'Shingles', stages: [16], height: 19.2 }, { text: 'Membrane', stages: [15], height: 17.9 }, { text: 'Roof boards', stages: [14], height: 16.6 }, { text: 'Trusses and rafters', stages: [13], height: 15.2 },
  { text: 'Ceiling boards', stages: [12], height: 12.8 }, { text: 'Walls: studs, wires, insulation, boards', stages: [3, 4, 5, 6, 8, 11, 17], height: 7.2 }, { text: 'Floors, kitchen, baths, furniture', stages: [7, 9, 10], height: 4.7 },
  { text: 'Slab', stages: [2], height: 2.95 }, { text: 'Pipes', stages: [1], height: 1.75 }, { text: 'Footings', stages: [0], height: 0.9 },
];
