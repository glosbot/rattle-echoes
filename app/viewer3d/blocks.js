// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Which parts of an assembly are in each other's way: found by looking from points on the surface of each part along the
// ways on which it could be taken out.
import * as THREE from '../vendor/three/build/three.module.js';

const V3 = THREE.Vector3;
const POINTS = 128;    // looked from on each part, spread evenly over its surface
const LEAN = 0.17;     // a face that leans less towards the way slides past what lies beside it (10 degrees)
const PRESSED = 0.05;  // mm; parts that touch may lie this deep in each other
const TOUCH = 0.3;     // mm; a part that is nearer than this holds the other one, or is held by it
const SHARE = 0.03;    // of the points that look along a way: with fewer that meet a part, only an edge of it is brushed, or a small hook
const LAYERS = 8;      // so many faces of one part are passed on the way out of it, at the most
const TURNED = 0.1;    // of the surface of a part: from this on its flat faces say that it is built in turned
const ALIKE = 1e-3;    // difference of two directions that are taken as one

/**
 * The ways on which parts are taken out: along x, y and z, and where parts are built in turned about one of these axes,
 * also along the two directions of most of them. The second half are the opposites of the first.
 * @param {{ part: { topology }, matrix: THREE.Matrix4 }[]} parts
 */
export function waysOut(parts) {
  const ways = [0, 1, 2].map((k) => new V3().setComponent(k, 1)), found = [];
  for (const { part: { topology: { faceNormal, area } }, matrix } of parts) {
    const all = area.reduce((sum, a) => sum + a, 0), own = [], n = new V3();
    for (let t = 0; t < area.length; t++) {
      if (area[t] < all * TURNED / 50) continue; // a piece of a curved face
      n.fromArray(faceNormal, t * 3).transformDirection(matrix);
      const across = n.toArray().findIndex((v) => Math.abs(v) < ALIKE);
      if (across < 0 || n.toArray().filter((v) => Math.abs(v) < ALIKE).length > 1) continue;
      let same = own.find((o) => o.across === across && Math.abs(o.n.dot(n)) > 1 - ALIKE * ALIKE);
      if (!same) own.push(same = { n: n.clone(), across, area: 0 });
      same.area += area[t];
    }
    for (const { n: way, across, area: some } of own) {
      if (some < all * TURNED) continue;
      const same = found.find((f) => f.across === across && (Math.abs(f.n.dot(way)) > 1 - ALIKE || Math.abs(f.n.dot(way)) < ALIKE));
      if (same) same.many++; else found.push({ n: way, across, many: 1 });
    }
  }
  const [most] = found.sort((a, b) => b.many - a.many);
  if (most?.many > 1) ways.push(most.n, ways[most.across].clone().cross(most.n).normalize());
  return [...ways, ...ways.map((w) => w.clone().negate())];
}

/**
 * @param {{ box: THREE.Box3, part: { bvh, topology }, matrix: THREE.Matrix4 }[]} parts at their assembled places
 * @param {THREE.Vector3[]} ways as `waysOut` gives them
 * @returns {Generator<void, { stops: Float32Array[][], holds: Float32Array[] }>} stops: `[w][p][q]`, how much part q stops part p on its way
 *   along `ways[w]`, near or far: the share of the lines from p along the way that meet q, or of those from q against it
 *   that meet p, 0 when it does not; holds: `[p][q]`, how much of the surface of p lies on q
 */
export function* blocks(parts, ways) {
  const n = parts.length, m = ways.length, looks = parts.map(({ matrix }) => new Look(matrix, ways));
  const met = ways.map(() => parts.map(() => new Uint16Array(n))), holds = parts.map(() => new Float32Array(n)), seen = ways.map(() => new Uint16Array(n)), at = new V3(), normal = new V3();
  for (const [i, p] of parts.entries()) {
    for (const [point, face] of spread(p)) {
      at.copy(point).applyMatrix4(p.matrix);
      normal.copy(face).transformDirection(p.matrix);
      ways.forEach((way, w) => {
        if (normal.dot(way) < LEAN) return;
        seen[w][i]++;
        for (let q = 0; q < n; q++) {
          const far = q !== i && towards(at, way, parts[q].box) ? looks[q].entry(parts[q].part, at, w) : Infinity;
          if (far < Infinity) met[w][i][q]++;
          if (far < TOUCH) holds[i][q] += 1 / POINTS;
        }
      });
      yield;
    }
  }
  const share = (w, p, q) => { const s = met[w][p][q] / (seen[w][p] || 1); return s > SHARE ? s : 0; };
  return { stops: ways.map((_, w) => parts.map((_, p) => Float32Array.from({ length: n }, (_, q) => Math.max(share(w, p, q), share((w + m / 2) % m, q, p))))), holds };
}

/** Whether a line from a point along a way comes through a box. */
function towards(at, way, { min, max }) {
  let from = -PRESSED, to = Infinity;
  for (const k of ['x', 'y', 'z']) {
    if (Math.abs(way[k]) < 1e-9) { if (at[k] <= min[k] || at[k] >= max[k]) return false; continue; }
    const a = (min[k] - at[k]) / way[k], b = (max[k] - at[k]) / way[k];
    from = Math.max(from, Math.min(a, b));
    to = Math.min(to, Math.max(a, b));
  }
  return from < to;
}

/** Looks at one part in its own coordinates. */
class Look {
  constructor(matrix, ways) {
    this.inverse = matrix.clone().invert();
    this.along = ways.map((way) => way.clone().transformDirection(this.inverse));
    this.from = new V3();
  }

  /** How far it is along the line to where it goes into the part, Infinity when it does not. From a point inside of it, as of a thread in its hole, it first has to come out. */
  entry(part, at, w) {
    this.from.copy(at).applyMatrix4(this.inverse);
    let near = -PRESSED;
    for (let i = 0; i < LAYERS; i++) {
      const hit = part.bvh.raycast(this.from, this.along[w], near, Infinity);
      if (!hit) return Infinity;
      if (!hit.back) return hit.distance;
      near = hit.distance + 1e-4;
    }
    return Infinity;
  }
}

/** Points on the surface of a part with the normals there, as many on each piece of it as its area asks for. */
function* spread({ part: { topology: { points, vertex, faceNormal, area } } }) {
  const all = area.reduce((sum, a) => sum + a, 0), a = new V3(), b = new V3(), c = new V3();
  let t = 0, passed = area[0];
  for (let i = 0; i < POINTS; i++) {
    const at = (i + 0.5) / POINTS * all;
    while (passed < at && t < area.length - 1) passed += area[++t];
    let u = (0.5 + i * 0.7548776662466927) % 1, v = (0.5 + i * 0.5698402909980532) % 1;
    if (u + v > 1) [u, v] = [1 - u, 1 - v];
    a.fromArray(points, vertex[t * 3] * 3);
    b.fromArray(points, vertex[t * 3 + 1] * 3).sub(a);
    c.fromArray(points, vertex[t * 3 + 2] * 3).sub(a);
    yield [a.addScaledVector(b, u).addScaledVector(c, v), new V3(faceNormal[t * 3], faceNormal[t * 3 + 1], faceNormal[t * 3 + 2])];
  }
}
