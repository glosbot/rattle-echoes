// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The drawing of a design without walls: the real edges of its parts, seen from one side, without those that something hides.

/** How far one looks at once, and how much deeper than the nearest surface an edge may lie to be seen. Metres. */
const CELL = 0.004, DEEP = 0.012;

/**
 * What one sees of the parts of some stages, as lines of points [u, v] on the paper: `right` and `up` are the directions of the paper.
 * Of parts with a name like `alone` only the outline is drawn, those with a name like `unseen` only hide others.
 */
function seen(data, parts, { right, up, stages, alone = /^$/, unseen = /^$/ }) {
  const back = [right[1] * up[2] - right[2] * up[1], right[2] * up[0] - right[0] * up[2], right[0] * up[1] - right[1] * up[0]];
  const dot = (a, [x, y, z]) => a[0] * x + a[1] * y + a[2] * z;
  const shown = parts.filter((part) => part.stage >= stages[0] && part.stage <= stages[1]);
  const box = [Infinity, Infinity, -Infinity, -Infinity];
  for (const { low, high } of shown) for (const p of [low, high]) [dot(right, p), dot(up, p)].forEach((v, a) => { box[a] = Math.min(box[a], v); box[a + 2] = Math.max(box[a + 2], v); });
  const [u0, v0] = [box[0] - 4 * CELL, box[1] - 4 * CELL], wide = Math.ceil((box[2] - u0) / CELL) + 4, tall = Math.ceil((box[3] - v0) / CELL) + 4;

  // The nearest part in every cell of the paper
  const depth = new Float32Array(wide * tall).fill(-Infinity), who = new Int32Array(wide * tall).fill(-1);
  for (const part of shown) {
    const [points, count, , half] = data.shapes[part.shape], from = parts.first.point[part.shape] * 3, start = parts.first.index[part.shape];
    const size = half / 32767 / 1000, at = [dot(right, part.at) - u0, dot(up, part.at) - v0, dot(back, part.at)], flat = new Float32Array(points * 3);
    for (let i = 0; i < points; i++) {
      const p = data.points.subarray(from + i * 3, from + i * 3 + 3);
      flat[i * 3] = (dot(right, p) * size + at[0]) / CELL; flat[i * 3 + 1] = (dot(up, p) * size + at[1]) / CELL; flat[i * 3 + 2] = dot(back, p) * size + at[2];
    }
    for (let i = 0; i < count; i += 3) {
      const [a, b, c] = [0, 1, 2].map((k) => data.indices[start + i + k] * 3);
      const [ax, ay, bx, by, cx, cy] = [flat[a], flat[a + 1], flat[b], flat[b + 1], flat[c], flat[c + 1]], area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
      if (area <= 1e-9) continue;
      for (let y = Math.ceil(Math.min(ay, by, cy)); y <= Math.max(ay, by, cy); y++) for (let x = Math.ceil(Math.min(ax, bx, cx)); x <= Math.max(ax, bx, cx); x++) {
        const k = ((x - ax) * (cy - ay) - (y - ay) * (cx - ax)) / area, l = ((bx - ax) * (y - ay) - (by - ay) * (x - ax)) / area;
        if (k < -1e-6 || l < -1e-6 || k + l > 1 + 1e-6) continue;
        const d = flat[a + 2] + (flat[b + 2] - flat[a + 2]) * k + (flat[c + 2] - flat[a + 2]) * l, n = y * wide + x;
        if (d > depth[n]) { depth[n] = d; who[n] = part.number; }
      }
    }
  }
  const lines = [];
  const add = (points, ink, first) => {
    const thin = straight(points, 0.0012);
    lines.push({ points: thin, ink, first, length: thin.slice(1).reduce((sum, p, i) => sum + Math.hypot(p[0] - thin[i][0], p[1] - thin[i][1]), 0) });
  };

  // Outlines: of everything together, and of the parts that are drawn alone
  const borders = (inside, ink) => {
    for (const ring of rings(inside, wide, tall)) if (ring.length * CELL > 0.25) add(even(ring).map(([x, y]) => [u0 + x * CELL, v0 + y * CELL]), ink, true);
  };
  borders((n) => who[n] >= 0, 'wall');
  borders((n) => who[n] >= 0 && alone.test(parts[who[n]].name), 'fixture');

  // Edges, as long as nothing lies before them
  for (const part of shown) {
    if (alone.test(part.name) || unseen.test(part.name)) continue;
    const half = data.shapes[part.shape][3], size = half / 32767 / 1000, at = [dot(right, part.at), dot(up, part.at), dot(back, part.at)];
    const [, r, g, b, opacity] = data.looks[part.look], ink = opacity < 1 ? 'window' : r + g + b < 0.2 ? 'block' : 'fixture';
    for (const chain of chains(data, parts.first, part.shape)) {
      const points = chain.map((p) => [dot(right, p) * size + at[0], dot(up, p) * size + at[1], dot(back, p) * size + at[2]]);
      let run = [], hidden = 0;
      const stop = () => { if (run.length > 1) add(run, ink, false); run = []; };
      for (let i = 0; i + 1 < points.length; i++) {
        const [a, b2] = [points[i], points[i + 1]], steps = Math.max(1, Math.ceil(Math.hypot(b2[0] - a[0], b2[1] - a[1]) / (2 * CELL)));
        for (let s = i ? 1 : 0; s <= steps; s++) {
          const [u, v, d] = a.map((value, k) => value + (b2[k] - value) * s / steps);
          const free = d > depth[Math.round((v - v0) / CELL) * wide + Math.round((u - u0) / CELL)] - DEEP;
          if (free) { run.push([u, v]); hidden = 0; } else if (++hidden > 1) stop();
        }
      }
      stop();
    }
  }
  // Two lines closer than a cell are one: the longer one stays
  const inked = new Uint8Array(wide * tall), kept = [];
  for (const line of lines.sort((a, b) => (b.first - a.first) || b.length - a.length)) {
    if (line.length < 0.02) continue;
    const cells = [];
    line.points.slice(1).forEach((b, i) => {
      const a = line.points[i], steps = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / CELL));
      for (let s = 0; s <= steps; s++) cells.push([Math.round((a[0] + (b[0] - a[0]) * s / steps - u0) / CELL), Math.round((a[1] + (b[1] - a[1]) * s / steps - v0) / CELL)]);
    });
    if (!line.first && cells.filter(([x, y]) => inked[y * wide + x]).length > 0.6 * cells.length) continue;
    for (const [x, y] of cells) for (let i = -1; i <= 1; i++) for (let j = -1; j <= 1; j++) inked[(y + j) * wide + x + i] = 1;
    kept.push(line);
  }
  return kept;
}

/** The edges of a shape as lines through many points; kept, because equal parts share a shape. */
function chains(data, first, shape) {
  data.chains ??= [];
  if (data.chains[shape]) return data.chains[shape];
  const from = first.edge[shape], found = [];
  let last = null;
  for (let i = 0; i < data.shapes[shape][2]; i += 2) {
    const [a, b] = [0, 1].map((k) => [...data.edges.subarray((from + i + k) * 3, (from + i + k) * 3 + 3)]), end = last?.at(-1);
    if (end && end[0] === a[0] && end[1] === a[1] && end[2] === a[2]) last.push(b); else found.push(last = [a, b]);
  }
  return (data.chains[shape] = found);
}

/** The borders of an area of cells as closed rings of corners. */
function rings(inside, wide, tall) {
  const next = new Map(), key = (x, y) => y * (wide + 1) + x, put = (a, b) => next.set(a, [...(next.get(a) ?? []), b]);
  for (let y = 1; y + 1 < tall; y++) for (let x = 1; x + 1 < wide; x++) {
    const n = y * wide + x;
    if (!inside(n)) continue;
    if (!inside(n - wide)) put(key(x, y), key(x + 1, y));
    if (!inside(n + 1)) put(key(x + 1, y), key(x + 1, y + 1));
    if (!inside(n + wide)) put(key(x + 1, y + 1), key(x, y + 1));
    if (!inside(n - 1)) put(key(x, y + 1), key(x, y));
  }
  const all = [];
  for (const start of next.keys()) {
    const ring = [];
    for (let at = start; next.get(at)?.length;) { ring.push([at % (wide + 1) - 0.5, Math.floor(at / (wide + 1)) - 0.5]); at = next.get(at).pop(); }
    if (ring.length > 3) all.push([...ring, ring[0]]);
  }
  return all;
}

/** A ring of steps as a smooth ring: every corner goes to the middle of its neighbours. */
function even(ring) {
  const n = ring.length - 1, reach = 4;
  const smooth = ring.slice(0, n).map((_, i) => [0, 1].map((a) => {
    let sum = 0;
    for (let k = -reach; k <= reach; k++) sum += ring[(i + k + n) % n][a];
    return sum / (2 * reach + 1);
  }));
  return [...smooth, smooth[0]];
}

/** The same line without the points that hardly bend it. */
function straight(points, near) {
  const keep = new Uint8Array(points.length), open = [[0, points.length - 1]];
  keep[0] = keep[points.length - 1] = 1;
  while (open.length) {
    const [i, j] = open.pop(), [a, b] = [points[i], points[j]], dx = b[0] - a[0], dy = b[1] - a[1], length = Math.hypot(dx, dy);
    let far = near, at = 0;
    for (let k = i + 1; k < j; k++) {
      const [x, y] = [points[k][0] - a[0], points[k][1] - a[1]], off = length < 1e-9 ? Math.hypot(x, y) : Math.abs(x * dy - y * dx) / length;
      if (off > far) { far = off; at = k; }
    }
    if (at) { keep[at] = 1; open.push([i, at], [at, j]); }
  }
  return points.filter((_, i) => keep[i]);
}
