// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What a measurement can snap to: the corners, edges and circles in the drawing of a part.
import * as THREE from '../vendor/three/build/three.module.js';

const V3 = THREE.Vector3;
const CORNER = Math.cos(THREE.MathUtils.degToRad(30));  // a stronger bend of the outline is a corner
const BEND = Math.cos(THREE.MathUtils.degToRad(35));    // a circle in the mesh bends less than this from line to line
const STRAIGHT = THREE.MathUtils.degToRad(0.15);       // a smaller bend only divides a straight line
const BULGE = 0.1;                                      // mm; a mesh does not stay further inside its curve than this
const SWEEP = THREE.MathUtils.degToRad(30);            // a shorter arc does not tell its radius
const EXACT = 0.005;                                   // of the radius; one that is less sure is approximate

/**
 * @returns {{ edges: Uint32Array, bent: Uint8Array, corners: number[], circle: Int32Array, circles: object[], faces: Map<number, number[]> }}
 *   edges: two points per edge; bent: 1 when an edge is a piece of a curve; corners: point numbers; circle: number of the circle an edge belongs to, or -1;
 *   circles: { center, normal, radius, path, closed, sweep, count, deviation, approximate }, the last four of the points
 *   that were fitted; faces: the circles at the rim of each face
 */
export function outline(part) { return part.outline ??= read(part); }

function read({ topology, faces: region }) {
  const { points, edges: all, feature } = topology, count = feature.length;
  const edges = new Uint32Array(count * 2), at = new Map();
  const point = (v) => new V3(points[v * 3], points[v * 3 + 1], points[v * 3 + 2]);
  feature.forEach((e, i) => {
    for (const k of [0, 1]) {
      const v = edges[i * 2 + k] = all[e + k];
      if (at.has(v)) at.get(v).push(i); else at.set(v, [i]);
    }
  });
  const other = (i, v) => (edges[i * 2] === v ? edges[i * 2 + 1] : edges[i * 2]);
  /** Cosine of the bend at `v` on the way from edge i to edge j. */
  const bend = (i, v, j) => { const p = point(v); return p.clone().sub(point(other(i, v))).normalize().dot(point(other(j, v)).sub(p).normalize()); };

  const corners = [], soft = [], bent = new Uint8Array(count), long = (i) => point(edges[i * 2]).distanceTo(point(edges[i * 2 + 1]));
  for (const [v, near] of at) {
    const turn = near.length === 2 ? bend(near[0], v, near[1]) : -1;
    if (turn < CORNER) { corners.push(v); continue; }
    if (turn < Math.cos(STRAIGHT)) soft.push([...near, Math.acos(turn)], [near[1], near[0], Math.acos(turn)]);
  }
  // A small bend is one of a curve, unless a curve with that bend would bulge far beyond a side of that length. A
  // straight side that runs into a round is much longer than the pieces of the round.
  for (const [i, j, angle] of soft) if (long(i) < long(j) * 4 && long(i) * angle / 8 < BULGE) bent[i] = 1;

  const circle = new Int32Array(count).fill(-1), circles = [], used = new Uint8Array(count);
  for (let seed = 0; seed < count; seed++) {
    if (used[seed]) continue;
    used[seed] = 1;
    // The line through this edge, on both sides as far as it goes without a corner.
    const path = [edges[seed * 2], edges[seed * 2 + 1]], run = [seed];
    let closed = false;
    for (const end of [0, 1]) {
      while (!closed) {
        const v = end ? path.at(-1) : path[0], last = end ? run.at(-1) : run[0];
        let best = -1, straight = BEND;
        for (const j of at.get(v)) {
          const b = used[j] ? -1 : bend(last, v, j);
          if (b > straight) { straight = b; best = j; }
        }
        if (best < 0) break;
        used[best] = 1;
        const to = other(best, v);
        if (end) { path.push(to); run.push(best); } else { path.unshift(to); run.unshift(best); }
        closed = path[0] === path.at(-1);
      }
    }
    for (const arc of arcs(path.map(point), closed)) {
      for (let i = arc.from; i < arc.to; i++) circle[run[i % run.length]] = circles.length;
      circles.push(arc.circle);
    }
  }

  const faces = new Map();
  feature.forEach((e, i) => {
    if (circle[i] < 0) return;
    for (const t of [all[e + 2], all[e + 3]]) {
      if (t < 0) continue;
      const list = faces.get(region[t]) ?? [];
      if (!list.includes(circle[i])) list.push(circle[i]);
      faces.set(region[t], list);
    }
  });
  return { edges, bent, corners, circle, circles, faces };
}

/** The circles in a line of points: `from` and `to` count its points; in a closed line `to` may pass its end. */
function arcs(points, closed) {
  const n = points.length - 1, found = [];
  if (n < 4) return found;
  const turn = (a, b, c) => b.clone().sub(a).angleTo(c.clone().sub(b));
  let knots = []; // the points where the line bends
  for (let i = closed ? 0 : 1; i < n; i++) if (turn(points[i ? i - 1 : n - 1], points[i], points[i + 1]) > STRAIGHT) knots.push(i);
  if (!closed) knots = [0, ...knots, n];
  const count = knots.length, at = (k) => points[k % n || (closed ? 0 : k)];
  /** The circle through the knots i to j, or null. */
  const through = (i, j) => {
    // An arc can end anywhere on a side of the polygon, a little inside the circle, so its ends do not count.
    const p = knots.slice(i, j + 1).map(at), last = p.length - 1, open = !closed || j - i < count, inner = open && last > 5;
    const own = inner ? p.slice(1, -1) : p, fit = fitCircle(own);
    if (!fit) return null;
    let deviation = 0;
    const { center, normal, radius } = fit, off = 0.004 * Math.min(1, radius / 5);
    let side = 0; // the longest of the polygon
    if (inner) for (let k = 2; k < last; k++) side = Math.max(side, p[k].distanceTo(p[k - 1]));
    for (const [k, q] of p.entries()) {
      const end = !k || k === last, d = q.clone().sub(center), high = d.dot(normal), out = Math.sqrt(Math.max(0, d.lengthSq() - high * high)) - radius;
      if (Math.abs(high) > off || out > off || out < -off - (end ? side * side / radius / 8 : 0)) return null;
      if (!inner || !end) deviation = Math.max(deviation, Math.abs(out));
      if (end) continue;
      // A straight line that runs into a rounded corner bends less there than a circle through both would.
      const a = q.distanceTo(p[k - 1]), b = q.distanceTo(p[k + 1]), due = (a, b) => Math.asin(Math.min(1, a / 2 / radius)) + Math.asin(Math.min(1, b / 2 / radius));
      const is = turn(p[k - 1], q, p[k + 1]), noise = 0.002 / Math.min(a, b);
      if (is < due(a, b) * 0.7 - noise || is > due(k === 1 ? Math.max(a, side) : a, k === last - 1 ? Math.max(b, side) : b) * 1.3 + noise) return null;
    }
    const sweep = turned(own, center), used = own.length;
    // How far the radius can be off: the less of the circle there is, the more a small deviation moves it. Few points hide some.
    const unsure = deviation * used / (used - 3) / (1 - Math.cos(sweep / 2));
    return { ...fit, path: p, closed: false, sweep, count: used, deviation, approximate: unsure > EXACT * radius };
  };
  if (closed && count > 4) {
    knots = [...knots, ...knots.map((k) => k + n)]; // once more around
    const whole = through(0, count);
    if (whole) {
      whole.path.pop();
      return [{ from: knots[0], to: knots[0] + n, circle: { ...whole, closed: true } }];
    }
  }
  // In a closed line begin where a circle ends, so that none is divided.
  let i = 0;
  if (closed) while (i < count && through(i, i + 4)) i++;
  for (const end = closed ? i + count : count - 1; i + 4 <= end;) {
    let j = i + 4, circle = through(i, j);
    if (!circle) { i++; continue; }
    for (let more; j < end && (more = through(i, j + 1)); j++) circle = more;
    if (turned(circle.path, circle.center) >= SWEEP) found.push({ from: knots[i], to: knots[j], circle });
    i = j;
  }
  return found;
}

/** The angle that a line of points runs around a centre. */
function turned(points, center) {
  const d = points.map((p) => p.clone().sub(center));
  return d.reduce((sum, v, i) => (i ? sum + v.angleTo(d[i - 1]) : 0), 0);
}

/** Least squares circle through points in the order of an arc, or null when they are straight. */
function fitCircle(points) {
  const middle = new V3(), normal = new V3();
  for (const p of points) middle.add(p);
  middle.divideScalar(points.length);
  const d = points.map((p) => p.clone().sub(points[0]));
  for (let i = 2; i < d.length; i++) normal.add(new V3().crossVectors(d[i - 1], d[i]));
  const size = Math.max(...d.map((p) => p.length()));
  if (normal.length() < size * size * 1e-3) return null;
  normal.normalize();
  const u = d.find((p) => p.length() > size * 0.3).clone();
  u.addScaledVector(normal, -u.dot(normal)).normalize();
  const v = new V3().crossVectors(normal, u);
  let uu = 0, uv = 0, vv = 0, ru = 0, rv = 0;
  for (const p of points) {
    const q = p.clone().sub(middle), x = q.dot(u), y = q.dot(v), r = x * x + y * y;
    uu += x * x; uv += x * y; vv += y * y; ru += r * x; rv += r * y;
  }
  const det = uu * vv - uv * uv;
  if (Math.abs(det) < 1e-12) return null;
  const x = (ru * vv - rv * uv) / det / 2, y = (rv * uu - ru * uv) / det / 2;
  return { center: middle.clone().addScaledVector(u, x).addScaledVector(v, y), normal, radius: Math.sqrt(x * x + y * y + (uu + vv) / points.length) };
}
