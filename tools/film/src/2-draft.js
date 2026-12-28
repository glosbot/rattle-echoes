// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The drawing: every line of the plan with the time at which it is drawn. Metres on paper.

const INK = {
  wall: [0.93, 0.95, 0.96], window: [0.13, 0.86, 0.94], door: [0.95, 0.85, 0.22], block: [0.56, 0.63, 0.68], fixture: [0.72, 0.82, 0.87],
  text: [0.9, 0.92, 0.93], dimension: [0.26, 0.78, 0.36], grid: [0.86, 0.34, 0.8], sheet: [0.62, 0.68, 0.73], faint: [0.36, 0.41, 0.46],
};
/** Openings that are drawn with panes, and that light falls out of at night. */
const PANED = ['window', 'slider', 'counter', 'shutter', 'stage'];
const LAYER = { walls: 0, openings: 1, blocks: 2, labels: 3, dimensions: 4, grid: 5, sheet: 6, sheets: 7 };

/** What the story says about its drawing, for a design that is not a house: DRAFT is explained in the README. */
const OWN = { size: 1, shift: [0, 0], scale: 'SCALE 1:100', frame: 0.5, views: [], ...(typeof DRAFT === 'undefined' ? {} : DRAFT) };
/** Letters, sheets and measures are made for a house of 14 m; a smaller design has them smaller by this much. */
const SIZE = OWN.size;

/** Letters of single lines on a grid of 4 by 6: pairs of digits are points, a space lifts the pen. */
const LETTERS = {
  A: '002640 1232', B: '00063645443303 3342413000', C: '4536160501103041', D: '00062644422000', E: '46060040 0333', F: '460600 0333',
  G: '45361605011030414323', H: '0006 4046 0343', I: '1030 1636 2026', J: '0110304146', K: '0006 4602 1440', L: '060040', M: '0006234640',
  N: '00064046', O: '100105163645413010', P: '00063645443303', Q: '100105163645413010 2240', R: '00063645443303 2340',
  S: '453616050413334241301001', T: '0646 2620', U: '060110304146', V: '062046', W: '0610233046', X: '0046 0640', Y: '062346 2320', Z: '06460040',
  0: '100105163645413010', 1: '152620 1030', 2: '05163645440040', 3: '05163645443313 334241301001', 4: '30360242', 5: '460603334241301001',
  6: '4536160501103041423303', 7: '064610', 8: '13040516364544331302011030414233', 9: '0110304145361605041343',
  '.': '2021', ',': '2110', '-': '1333', '×': '1135 1531', '/': '0046', ':': '2122 2425', '=': '1232 1434', '+': '2125 0343', ' ': '',
};

function drawing(data, parts, T) {
  const pen = [];
  const line = (layer, ink, width, a, b, from, to, gone = 1e6) =>
    pen.push({ layer, ink, width, a, b, from, to: Math.max(to, from + 0.02), gone });
  const path = (layer, ink, width, points, from, to, gone) => {
    const lengths = points.slice(1).map((p, i) => Math.hypot(p[0] - points[i][0], p[1] - points[i][1]));
    const all = lengths.reduce((a, b) => a + b, 0) || 1;
    let done = 0;
    for (let i = 0; i < lengths.length; i++) {
      line(layer, ink, width, points[i], points[i + 1], from + (to - from) * done / all, from + (to - from) * (done + lengths[i]) / all, gone);
      done += lengths[i];
    }
  };
  const circle = (layer, ink, width, [x, y], r, from, to, turn = [0, 360]) => {
    const n = Math.max(6, Math.round(Math.abs(turn[1] - turn[0]) / 12));
    path(layer, ink, width, Array.from({ length: n + 1 }, (_, i) => {
      const a = (turn[0] + (turn[1] - turn[0]) * i / n) * Math.PI / 180;
      return [x + r * Math.cos(a), y + r * Math.sin(a)];
    }), from, to);
  };
  /** Text around or beside a place; `turned` writes it upwards. */
  const write = (layer, ink, width, text, [x, y], size, from, to, { align = 0.5, turned = false } = {}) => {
    const step = size / 6 * 5.4, wide = text.length * step - size / 6 * 1.4;
    [...text.toUpperCase()].forEach((letter, i) => {
      const strokes = LETTERS[letter];
      if (strokes === undefined) throw new Error(`No letter for ${letter}`);
      const start = mix(from, to, i / text.length);
      for (const stroke of strokes.split(' ').filter(Boolean)) {
        const points = stroke.match(/../g).map(([a, b]) => {
          const u = -wide * align + i * step + a * size / 6, v = (b - 3) * size / 6;
          return turned ? [x - v, y + u] : [x + u, y + v];
        });
        path(layer, ink, width, points, start, start + 0.06);
      }
    });
  };
  const m = (v) => v / 1000;
  const walls = data.plan.walls;
  const events = [];
  const say = (time, text) => events.push({ time, text });

  // Walls: both faces, wall after wall; the pieces inside an opening go when the opening comes
  const wallTime = (i) => T.walls[0] + (T.walls[1] - T.walls[0]) * i / walls.length;
  const wallStep = (T.walls[1] - T.walls[0]) / walls.length;
  let number = 0;
  const openings = walls.flatMap((wall, i) => wall.openings.map((opening) => ({ ...opening, wall, index: i, number: ++number })));
  const openTime = (n) => T.openings[0] + (T.openings[1] - T.openings[0]) * (n - 1) / openings.length;
  walls.forEach((wall, i) => {
    say(wallTime(i), `WALL  from ${wall.start.map(Math.round).join(',')}  to ${wall.end.map(Math.round).join(',')}  depth ${wall.depth}`);
  });
  for (const [x0, y0, x1, y1, i] of data.plan.lines) {
    const flat = y0 === y1;
    const back = flat ? walls[i].end[0] < walls[i].start[0] : walls[i].end[1] < walls[i].start[1];
    const cuts = openings.filter((o) => o.index === i).flatMap((o) => [o.sizes[0], o.sizes[1]]);
    const [low, high] = flat ? [Math.min(x0, x1), Math.max(x0, x1)] : [Math.min(y0, y1), Math.max(y0, y1)];
    const stops = [low, ...cuts.filter((c) => c > low && c < high).sort((a, b) => a - b), high];
    for (let s = 0; s + 1 < stops.length; s++) {
      const middle = (stops[s] + stops[s + 1]) / 2;
      const hole = openings.find((o) => o.index === i && middle > o.sizes[0] && middle < o.sizes[1]);
      const [a, b] = back ? [stops[s + 1], stops[s]] : [stops[s], stops[s + 1]];
      const place = (v) => (back ? high - v : v - low) / (high - low);
      const at = (v) => (flat ? [m(v), m(y0)] : [m(x0), m(v)]);
      line(LAYER.walls, INK.wall, 2.1, at(a), at(b), wallTime(i) + wallStep * 1.3 * place(a), wallTime(i) + wallStep * 1.3 * place(b), hole ? openTime(hole.number) : undefined);
    }
  }

  // Openings
  const deepest = Math.max(...data.plan.walls.map((wall) => wall.depth));
  for (const { kind, facts, sizes: [from, to, sill, head], wall, number: n } of openings) {
    const flat = wall.start[1] === wall.end[1], length = Math.hypot(wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]);
    const dx = (wall.end[0] - wall.start[0]) / length, dy = (wall.end[1] - wall.start[1]) / length;
    const face = flat ? wall.start[1] : wall.start[0], inside = flat ? face + dx * wall.depth : face - dy * wall.depth;
    const at = (u, v) => (flat ? [m(u), m(v)] : [m(v), m(u)]);
    const t = openTime(n), put = (ink, a, b, late = 0) => line(LAYER.openings, ink, 1.8, a, b, t + late, t + late + 0.14);
    put(INK.wall, at(from, face), at(from, inside)); put(INK.wall, at(to, face), at(to, inside));
    const glass = PANED.includes(kind);
    say(t, `OPENING  ${kind}  ${Math.round(from)}..${Math.round(to)}  sill ${Math.round(sill)}  head ${Math.round(head)}`);
    const middle = (face + inside) / 2;
    if (glass) {
      for (const v of [face, middle, inside]) put(INK.window, at(from, v), at(to, v), 0.04);
      if (kind === 'slider') put(INK.window, at((from + to) / 2, face), at((from + to) / 2, inside), 0.1);
    } else if (kind === 'closet') {
      put(INK.door, at(from, mix(face, inside, 0.35)), at(mix(from, to, 0.54), mix(face, inside, 0.35)));
      put(INK.door, at(mix(from, to, 0.46), mix(face, inside, 0.65)), at(to, mix(face, inside, 0.65)));
    } else if (kind !== 'passage') {
      const outer = kind === 'front' || kind === 'back';
      const high = facts[0] === 1, wide = to - from, hinge = high ? to : from;
      const up = outer ? Math.sign(inside - face) : facts[1] === 1 ? 1 : -1;
      const edge = up > 0 ? Math.max(face, inside) : Math.min(face, inside);
      put(INK.door, at(hinge, edge), at(hinge, edge + up * wide), 0.05);
      const swing = Array.from({ length: 13 }, (_, i) => {
        const a = i / 12 * Math.PI / 2;
        return at(hinge + (high ? -1 : 1) * wide * Math.sin(a), edge + up * wide * Math.cos(a));
      });
      path(LAYER.openings, INK.door, 1.3, swing, t + 0.1, t + 0.3);
    }
    if (kind !== 'passage') {
      // The number stands outside of an outer wall
      const free = wall.depth === deepest ? face + Math.sign(face - inside) * 480 : (kind === 'closet' ? face - 420 : face + (facts[1] === 1 ? -330 : 420));
      const place = at((from + to) / 2, free), ink = glass ? INK.window : INK.door;
      circle(LAYER.openings, ink, 1.2, place, 0.19, t + 0.1, t + 0.26);
      write(LAYER.openings, ink, 1.2, String(n), place, 0.16, t + 0.16, t + 0.3);
    }
  }

  // Furniture and fixtures: the outline of every part from above
  const blocks = parts.filter((part) => FURNITURE.includes(part.stage) && !UNSEEN.test(part.name) && part.size[0] * part.size[1] > 0.012);
  blocks.sort((a, b) => a.center[0] + a.center[1] * 0.4 - b.center[0] - b.center[1] * 0.4);
  let spoken = '';
  blocks.forEach((part, i) => {
    const t = mix(T.blocks[0], T.blocks[1], i / blocks.length);
    const outline = footprint(data, parts.first, part);
    if (outline.length < 3) return;
    path(LAYER.blocks, part.stage === FURNITURE[0] ? INK.fixture : INK.block, 1.3, [...outline, outline[0]], t, t + 0.22);
    if (part.name !== spoken && i % 4 === 0) {
      say(t, `BLOCK  "${(spoken = part.name)}"  at ${part.center.slice(0, 2).map((v) => Math.round(v * 1000)).join(',')}`);
    }
  });

  // Rooms
  data.plan.rooms.forEach((room, i) => {
    const t = mix(T.labels[0], T.labels[1], i / data.plan.rooms.length);
    const { at = room.label, size = 0.23, lines = [room.name] } = LABELS[room.name] ?? {};
    const [x0, y0, x1, y1] = room.parts[0], place = at.map(m);
    lines.forEach((words, n) => write(LAYER.labels, INK.text, 1.7, words, [place[0], place[1] - n * size * 1.6], size, t, t + 0.18));
    write(LAYER.labels, INK.block, 1.2, `${Math.round(x1 - x0)}×${Math.round(y1 - y0)}`, [place[0], place[1] - size * (lines.length * 1.6 - 0.05)], Math.max(size * 0.62, 0.1), t + 0.1, t + 0.28);
    say(t, `TEXT  "${room.name}"  ${Math.round(x1 - x0)} × ${Math.round(y1 - y0)}`);
  });

  // Dimensions: rows of measures around the plan
  ROWS.forEach(({ flat, at, from, stops, zero = 0 }, r) => {
    const start = mix(T.dimensions[0], T.dimensions[1], r / ROWS.length), each = 0.34 / stops.length, k = SIZE;
    const place = (u, v) => (flat ? [m(u), v] : [v, m(u)]);
    const put = (a, b, t, width = 1.1) => line(LAYER.dimensions, INK.dimension, width, a, b, t, t + 0.12);
    stops.forEach((stop, i) => {
      const t = start + i * each, tick = 0.09 * k;
      put(place(stop, from + Math.sign(at - from) * 0.12 * k), place(stop, at + Math.sign(at - from) * 0.15 * k), t);
      put(place(stop - tick * 1000, at - tick), place(stop + tick * 1000, at + tick), t, 1.8);
      if (!i) return;
      const wide = Math.round(stop - stops[i - 1]);
      put(place(stops[i - 1], at), place(stop, at), t);
      write(LAYER.dimensions, INK.dimension, 1.25, String(wide), flat ? [m(stop - wide / 2), at + 0.2 * k] : [at - 0.2 * k, m(stop - wide / 2)], (wide < 500 * k ? 0.13 : 0.19) * k, t, t + 0.12, { turned: !flat });
      if (i % 3 === 1) say(t, `DIMENSION  ${Math.round(place(stops[i - 1], 0)[flat ? 0 : 1] * 1000 - zero)} to ${Math.round(stop - zero)}  =  ${wide}`);
    });
  });

  // The grid of the building
  const axes = [...AXES.x.map(([name, at]) => [name, at, 0]), ...AXES.y.map(([name, at]) => [name, at, 1])];
  axes.forEach(([name, at, upright], i) => {
    const t = mix(T.grid[0], T.grid[1], i / axes.length), place = (u) => (upright ? [u, at] : [at, u]), k = SIZE;
    const [low, high] = upright ? AXES.alongX : AXES.alongY;
    for (let u = low; u < high; u += 0.9 * k) line(LAYER.grid, INK.grid, 0.8, place(u), place(Math.min(u + 0.6 * k, high)), t + (u - low) / k * 0.02, t + (u - low) / k * 0.02 + 0.03);
    circle(LAYER.grid, INK.grid, 1.5, place(low - 0.38 * k), 0.38 * k, t, t + 0.2);
    write(LAYER.grid, INK.grid, 1.6, name, place(low - 0.38 * k), 0.32 * k, t + 0.1, t + 0.2);
  });
  say(T.grid[0], `GRID  ${AXES.x.map(([n]) => n).join(' ')}  ×  ${AXES.y.map(([n]) => n).join(' ')}`);

  // Sheets
  const solo = VIEWS.find((view) => view.first);
  // How far a sheet reaches around the zero of the plan, and from sheet to sheet
  const { left, right, low, high, step } = { left: -6.6, right: 23.6, low: -8.2, high: 13.4, step: [32, 24], ...SITE.sheet }, strip = right - 3.6;
  const sheets = SHEETS.map((sheet, i) => {
    const k = SIZE, x = (i % 3) * step[0] * k + OWN.shift[0], y = Math.floor(i / 3) * -step[1] * k + OWN.shift[1];
    const t = i === 0 ? T.sheet[0] : i === solo?.sheet ? T.elevation[0] - 0.3 : T.sheets[0] + i * 0.12;
    const layer = i === 0 ? LAYER.sheet : LAYER.sheets;
    const box = (ink, width, [x0, y0, x1, y1]) => path(layer, ink, width, [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]].map(([u, v]) => [u * k + x, v * k + y]), t, t + 0.5);
    box(INK.sheet, 2.2, [left, low, right, high]); box(INK.faint, 1, [left - 0.3, low - 0.3, right + 0.3, high + 0.3]);
    line(layer, INK.sheet, 1.6, [x + strip * k, y + low * k], [x + strip * k, y + high * k], t + 0.2, t + 0.5);
    for (const v of [-5.4, -3.2, -1, 9.6]) line(layer, INK.sheet, 1.1, [x + strip * k, y + v * k], [x + right * k, y + v * k], t + 0.3, t + 0.5);
    const text = (words, v, size, ink = INK.text) => write(layer, ink, size > 0.5 ? 2.6 : 1.3, words, [x + (strip + 1.8) * k, y + v * k], size * k, t + 0.3, t + 0.6);
    text(sheet.code, -7, 0.75, INK.wall); text(sheet.title, -4.3, 0.21); text(sheet.scale ?? OWN.scale, -2.1, 0.21, INK.sheet);
    TITLE.forEach((words, n) => text(words, [12.4, 11.6, 10.6][n], n === 2 ? 0.27 : 0.21, n === 2 ? INK.window : INK.text));
    return { ...sheet, x, y, t };
  });
  say(T.sheet[0], `SHEET  ${SHEETS[0].code}  ${SHEETS[0].title.toLowerCase()}  ${OWN.scale.split(' ')[1]}`);

  /** The levels beside an elevation. */
  const levels = (x, y, wide, t) => LEVELS.forEach(([z, name], i) => {
    const k = SIZE;
    line(LAYER.sheets, INK.dimension, 1, [x - wide / 2 - 0.8 * k, y + z], [x - wide / 2 + (i ? 0.6 * k : wide + 0.8 * k), y + z], t + i * 0.08, t + i * 0.08 + 0.3);
    write(LAYER.sheets, INK.dimension, 1.1, `${name} ${z < 0 ? '-' : '+'}${Math.round(Math.abs(z * 1000))}`, [x - wide / 2 - 0.9 * k, y + z + (i === 0 ? -0.26 : 0.16) * k], 0.18 * k, t + i * 0.08, t + 0.4, { align: 1 });
  });
  const views = VIEWS.map((view) => {
    const sheet = sheets[view.sheet], [u, v] = view.on;
    const x = sheet.x + u, y = sheet.y + v, k = SIZE;
    const t = view.first ? T.elevation[0] : sheet.t + 0.2;
    if (view.upright) levels(x, y - (view.low + view.tall / 2), view.wide * 0.8, t);
    write(LAYER.sheets, INK.text, 1.6, view.title, [x, y - view.tall / 2 * (view.zoom ?? 1) - 0.35 * k], 0.3 * k, t, t + 0.3);
    return { ...view, center: [x, y], from: t, to: t + (view.first ? T.elevation[1] - T.elevation[0] : 0.7) };
  });
  const alone = views.find((view) => view.first);
  if (alone) say(T.elevation[0], `PROJECT  ${alone.title.toLowerCase()}  hidden lines off  >  ${sheets[alone.sheet].code}`);
  sheets.slice(1).forEach((sheet, i) => i + 1 !== solo?.sheet && say(sheet.t + 0.3, `SHEET  ${sheet.code}  ${sheet.title.toLowerCase()}`));

  // Views of the edges themselves, each in a layer of its own, so that it can stand up from the paper
  const folds = OWN.views.map((view, n) => {
    const layer = LAYER.sheets + 1 + n, [x, y] = view.on, [from, to] = view.time;
    const center = [dot3(view.right, view.middle), dot3(view.up, view.middle)];
    const lines = seen(data, parts, view), outer = lines.filter((one) => one.first), inner = lines.filter((one) => !one.first);
    const low = Math.min(...lines.map((one) => one.points[0][0])), wide = Math.max(...lines.map((one) => one.points[0][0])) - low;
    const put = (one, t, long) => path(layer, INK[one.ink], one.first ? 2.1 : 1.15, one.points.map(([u, v]) => [u - center[0] + x, v - center[1] + y]), t, t + long);
    outer.forEach((one) => put(one, from, clamp(one.length / 9, 0.25, (to - from) * 0.8)));
    inner.forEach((one) => put(one, mix(from + (to - from) * 0.15, to - 0.3, (one.points[0][0] - low) / wide), clamp(one.length / 4, 0.1, 0.4)));
    if (view.title) write(LAYER.labels, INK.text, 1.5, view.title, [x, y - view.tall / 2 - 0.4 * SIZE], 0.3 * SIZE, to - 0.4, to);
    say(from, view.say);
    return { ...view, layer };
  });

  return { pen, events, sheets, views, openings, folds };
}

function dot3(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }

/** The outline of a part from above; a part that nearly fills its box is drawn as the box, so that rounded corners stay clear. */
function footprint(data, first, part) {
  const [count, , , half] = data.shapes[part.shape], from = first.point[part.shape] * 3, { turn } = part;
  const place = (i, a) => (turn ? [0, 1, 2].reduce((sum, k) => sum + turn[k * 3 + a] * data.points[from + i * 3 + k], 0) : data.points[from + i * 3 + a]);
  const ring = hull(Array.from({ length: count }, (_, i) => [0, 1].map((a) => place(i, a) / 32767 * half / 1000 + part.at[a])));
  const area = ring.reduce((sum, [x, y], i) => { const [u, v] = ring[(i + 1) % ring.length]; return sum + (x * v - u * y) / 2; }, 0);
  const [x0, y0] = part.low, [x1, y1] = part.high;
  return !turn && area > 0.86 * (x1 - x0) * (y1 - y0) ? [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] : ring;
}

/** The convex outline of points, without corners that hardly turn. */
function hull(points) {
  const sorted = points.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const turn = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (list) => {
    const chain = [];
    for (const p of list) {
      while (chain.length > 1 && turn(chain.at(-2), chain.at(-1), p) <= 1e-6) chain.pop();
      chain.push(p);
    }
    return chain.slice(0, -1);
  };
  const ring = [...half(sorted), ...half([...sorted].reverse())];
  return ring.filter((p, i) => { const q = ring[(i + 1) % ring.length]; return Math.hypot(p[0] - q[0], p[1] - q[1]) > 0.012; });
}
