// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What the triangles of a part say about its shape: which corners are one point, which triangles meet at an edge, which
// edges are folds of the drawing and which triangles lie in one plane or on one curved face. A design can have half a
// million triangles, so the numbers stay in typed arrays and nothing is made anew for each triangle.
import * as THREE from '../vendor/three/build/three.module.js';

/** Two triangles whose normals have a smaller product than this fold sharply: an edge of the drawing. */
export const CREASE = Math.cos(THREE.MathUtils.degToRad(30));
const FLAT = Math.cos(THREE.MathUtils.degToRad(0.6));  // below this fold two triangles are one plane
const EVEN = 2 * Math.sin(THREE.MathUtils.degToRad(0.05) / 2); // normals that differ by less are the same in a shown angle
const PLANE = Math.cos(THREE.MathUtils.degToRad(2));
const AGREE = Math.cos(THREE.MathUtils.degToRad(10));
const SAME = 0.002;                                    // mm; closer to a plane than this lies in it
const SLIVER = 2e-4;                                   // of its length; a lower triangle has no reliable normal
const NEEDLE = 0.03;                                   // mm; a lower triangle is a leftover of the mesher at a round
const LOW = 0.3;                                       // mm; the normal of a lower triangle can be off
const WELD = 1e4;                                      // vertices closer than 0.1 µm are one
const SCRAP = 0.15;                                    // of the size of the part; a shorter line with a loose end is no edge

/** The square of the length of a vector. `Math.hypot` takes several times as long. */
const square = (x, y, z) => x * x + y * y + z * z;

/** The product of the normals of two triangles: the cosine of the fold between them. */
const product = (normals, a, b) => normals[a * 3] * normals[b * 3] + normals[a * 3 + 1] * normals[b * 3 + 1] + normals[a * 3 + 2] * normals[b * 3 + 2];

/**
 * What the drawing of a part needs to know about its triangles.
 * @param {Float32Array} positions x, y, z per vertex, mm
 * @param {Uint32Array} corner the vertices of the triangles, three each
 * @returns {{ points: Float32Array, vertex: Uint32Array, faceNormal: Float32Array, area: Float32Array, edges: Int32Array, open: boolean, feature: number[], curved: number[] }}
 *   points: x, y, z of the welded vertices; vertex: the points of the triangles; faceNormal, area: of the triangles;
 *   edges: four numbers each, two points, a triangle and the other one or -1; open: there is an edge with one triangle, so
 *   the mesh encloses no volume; feature, curved: places in `edges` of those of the drawing and of those inside a curved face
 */
export function buildTopology(positions, corner) {
  const welded = weld(positions, corner), flat = normals(welded), { edges, beside } = meet(welded), { faceNormal, area } = flat;
  mendNormals({ ...welded, ...flat, beside });
  return { ...welded, faceNormal, area, edges, ...lines(welded.points, faceNormal, edges) };
}

/** The smooth face of each triangle, numbered from 0: what no fold of the drawing divides. */
export function smoothFaces({ faceNormal, edges, area: { length: n } }) {
  const smooth = new Groups(n), region = new Uint32Array(n), number = new Int32Array(n).fill(-1);
  for (let e = 0; e < edges.length; e += 4) if (edges[e + 3] >= 0 && product(faceNormal, edges[e + 2], edges[e + 3]) >= CREASE) smooth.join(edges[e + 2], edges[e + 3]);
  let many = 0;
  for (let t = 0; t < n; t++) {
    const r = smooth.find(t);
    if (number[r] < 0) number[r] = many++;
    region[t] = number[r];
  }
  return region;
}

/** The area of the plane that each triangle lies in, mm². */
export function planeAreas({ faceNormal, edges, area }) {
  const flat = planes(faceNormal, edges, area.length), all = flat.sums(area);
  for (let t = 0; t < all.length; t++) all[t] = all[flat.find(t)];
  return all;
}

/**
 * 1 for each triangle that is a facet: it stands for a piece of a curved face, so its normal is not that of the face. A
 * flat face that runs into a round is much larger than the facets of the round. In a fine mesh the folds are so small
 * that the pieces between them count, and where they add up a normal is not that of the whole piece.
 */
export function facets({ faceNormal, edges, area }) {
  const n = area.length, flat = planes(faceNormal, edges, n), even = new Groups(n), folds = [], facet = new Uint8Array(n); // folds: edges between two directions on one face
  for (let e = 0; e < edges.length; e += 4) {
    const a = edges[e + 2], b = edges[e + 3];
    if (b < 0 || product(faceNormal, a, b) < CREASE) continue;
    if (square(faceNormal[a * 3] - faceNormal[b * 3], faceNormal[a * 3 + 1] - faceNormal[b * 3 + 1], faceNormal[a * 3 + 2] - faceNormal[b * 3 + 2]) < EVEN * EVEN) even.join(a, b); else folds.push(e);
  }
  for (const pieces of [flat, even]) {
    const size = pieces.sums(area), beside = new Float32Array(n);
    for (const e of folds) {
      const a = pieces.find(edges[e + 2]), b = pieces.find(edges[e + 3]);
      if (a === b) continue;
      if (size[b] > beside[a]) beside[a] = size[b];
      if (size[a] > beside[b]) beside[b] = size[a];
    }
    for (let t = 0; t < n; t++) { const g = pieces.find(t); if (beside[g] * 4 > size[g]) facet[t] = 1; }
  }
  const whole = new Float32Array(n * 3), bowed = new Uint8Array(n);
  for (let t = 0; t < n; t++) { const g = even.find(t); for (let k = 0; k < 3; k++) whole[g * 3 + k] += area[t] * faceNormal[t * 3 + k]; }
  for (let t = 0; t < n; t++) {
    const g = even.find(t) * 3, l = Math.sqrt(square(whole[g], whole[g + 1], whole[g + 2])) || 1;
    if (square(faceNormal[t * 3] - whole[g] / l, faceNormal[t * 3 + 1] - whole[g + 1] / l, faceNormal[t * 3 + 2] - whole[g + 2] / l) > EVEN * EVEN) bowed[g / 3] = 1;
  }
  for (let t = 0; t < n; t++) if (bowed[even.find(t)]) facet[t] = 1;
  return facet;
}

/** Vertices at one place are one point. Coordinates that are not numbers are an error. */
function weld(positions, corner) {
  const count = positions.length / 3, points = new Float32Array(positions.length), vertex = new Uint32Array(corner.length), pointOf = new Int32Array(count).fill(-1);
  let size = 16;
  while (size < count) size *= 2;
  const newest = new Int32Array(size).fill(-1), before = new Int32Array(count); // the points by a mix of their coordinates, as chains
  let end = 0;
  for (let i = 0; i < corner.length; i++) {
    const c = corner[i];
    if (pointOf[c] < 0) {
      const x = positions[c * 3], y = positions[c * 3 + 1], z = positions[c * 3 + 2];
      if (!Number.isFinite(x + y + z)) throw new Error('A part has coordinates that are not numbers.');
      const a = Math.round(x * WELD), b = Math.round(y * WELD), d = Math.round(z * WELD);
      let h = Math.imul(a, 73856093) ^ Math.imul(b, 19349663) ^ Math.imul(d, 83492791);
      h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d);
      h = (h ^ (h >>> 13)) & (size - 1);
      let p = newest[h];
      while (p >= 0 && !(Math.round(points[p * 3] * WELD) === a && Math.round(points[p * 3 + 1] * WELD) === b && Math.round(points[p * 3 + 2] * WELD) === d)) p = before[p];
      if (p < 0) {
        p = end++;
        points[p * 3] = x; points[p * 3 + 1] = y; points[p * 3 + 2] = z;
        before[p] = newest[h];
        newest[h] = p;
      }
      pointOf[c] = p;
    }
    vertex[i] = pointOf[c];
  }
  return { points: points.slice(0, end * 3), vertex };
}

/** Normal and area of every triangle, and which are too thin for a normal that can be trusted. */
function normals({ points, vertex }) {
  const n = vertex.length / 3, faceNormal = new Float32Array(n * 3), area = new Float32Array(n), slivers = [], needles = [], low = [];
  for (let t = 0; t < n; t++) {
    const a = vertex[t * 3] * 3, b = vertex[t * 3 + 1] * 3, c = vertex[t * 3 + 2] * 3;
    const ux = points[b] - points[a], uy = points[b + 1] - points[a + 1], uz = points[b + 2] - points[a + 2];
    const vx = points[c] - points[a], vy = points[c + 1] - points[a + 1], vz = points[c + 2] - points[a + 2];
    const x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
    const l = Math.sqrt(square(x, y, z)), longest = Math.max(square(ux, uy, uz), square(vx, vy, vz), 1e-12);
    if (l < longest * SLIVER) slivers.push(t); // takes that of its neighbour later
    else {
      faceNormal[t * 3] = x / l; faceNormal[t * 3 + 1] = y / l; faceNormal[t * 3 + 2] = z / l;
      if (l < Math.sqrt(longest) * NEEDLE) needles.push(t);
      else if (l < Math.sqrt(longest) * LOW) low.push(t);
    }
    area[t] = l / 2;
  }
  return { faceNormal, area, slivers, needles, low };
}

/**
 * Each edge with its two triangles, and for each side of a triangle the triangle beside it, or -1. A third triangle on
 * the same edge starts a new entry. A triangle with two equal corners has no edges, so that its neighbours meet.
 */
function meet({ points, vertex }) {
  const all = new Int32Array(vertex.length * 4), edgeOf = new Int32Array(vertex.length), beside = new Int32Array(vertex.length);
  const newest = new Int32Array(points.length / 3).fill(-1), before = new Int32Array(vertex.length); // the edges by their lower point, as chains
  let end = 0;
  for (let i = 0; i < vertex.length; i += 3) {
    if (vertex[i] === vertex[i + 1] || vertex[i + 1] === vertex[i + 2] || vertex[i + 2] === vertex[i]) { edgeOf[i] = edgeOf[i + 1] = edgeOf[i + 2] = -1; continue; }
    for (let k = 0; k < 3; k++) {
      const a = vertex[i + k], b = vertex[k === 2 ? i : i + k + 1], low = a < b ? a : b, high = a < b ? b : a;
      let e = newest[low];
      while (e >= 0 && all[e] !== high && all[e + 1] !== high) e = before[e / 4];
      if (e < 0 || all[e + 3] >= 0) {
        e = end;
        all[e] = a; all[e + 1] = b; all[e + 2] = i / 3; all[e + 3] = -1;
        before[e / 4] = newest[low];
        newest[low] = e;
        end += 4;
      } else all[e + 3] = i / 3;
      edgeOf[i + k] = e;
    }
  }
  for (let i = 0; i < vertex.length; i++) { const e = edgeOf[i]; beside[i] = e < 0 ? -1 : all[e + 2] === ((i / 3) | 0) ? all[e + 3] : all[e + 2]; }
  return { edges: all.slice(0, end), beside };
}

/** Gives thin triangles the normal of a neighbour where their own is only noise, or they would show as small spikes. */
function mendNormals({ points, vertex, faceNormal, beside, slivers, needles, low }) {
  const n = vertex.length / 3, sure = new Uint8Array(n).fill(1), doubtful = new Uint8Array(n);
  const fold = (a, b) => product(faceNormal, a, b);
  const take = (t, o) => { for (let k = 0; k < 3; k++) faceNormal[t * 3 + k] = faceNormal[o * 3 + k]; };
  const inPlane = (t, o) => {
    const p = vertex[o * 3] * 3;
    for (let k = 0; k < 3; k++) {
      const v = vertex[t * 3 + k] * 3;
      if (Math.abs((points[v] - points[p]) * faceNormal[o * 3] + (points[v + 1] - points[p + 1]) * faceNormal[o * 3 + 1] + (points[v + 2] - points[p + 2]) * faceNormal[o * 3 + 2]) > SAME) return false;
    }
    return true;
  };
  /** The square of the length of side k of a triangle. */
  const side = (t, k) => { const a = vertex[t * 3 + k] * 3, b = vertex[k === 2 ? t * 3 : t * 3 + k + 1] * 3; return square(points[a] - points[b], points[a + 1] - points[b + 1], points[a + 2] - points[b + 2]); };

  // A thin triangle that agrees with a good neighbour is right as it is; one that lies in the plane of a
  // good neighbour takes its normal when its own is only noise. From there on it is a good neighbour itself.
  const thin = slivers.concat(needles, low);
  for (const t of thin) sure[t] = 0;
  for (let next = thin; next.length;) {
    const now = next;
    next = [];
    for (const t of now) {
      if (sure[t]) continue;
      let plane = -1, agrees = false;
      for (let k = 0; k < 3 && plane < 0; k++) {
        const o = beside[t * 3 + k];
        if (o < 0 || !sure[o]) continue;
        if (inPlane(t, o)) plane = o; else if (fold(o, t) > AGREE) agrees = true;
      }
      if (plane < 0 && !agrees) continue;
      if (plane >= 0 && fold(plane, t) < PLANE) take(t, plane);
      sure[t] = 1;
      for (let k = 0; k < 3; k++) { const o = beside[t * 3 + k]; if (o >= 0 && !sure[o]) next.push(o); }
    }
  }

  // The other slivers and needles take the normal of the neighbour on their longest side. But needles that agree with
  // their neighbours on both long sides, one after the other, are the strips of a fine round.
  for (const list of [slivers, needles]) for (const t of list) if (!sure[t]) doubtful[t] = 1;
  const strip = new Uint8Array(n), short = new Uint8Array(n); // short: which side is not a long one
  /** Whether a condition holds for the neighbours on both long sides. */
  const bothLong = (t, holds) => { for (let k = 0; k < 3; k++) if (k !== short[t] && !holds(beside[t * 3 + k])) return false; return true; };
  const strips = needles.filter((t) => {
    if (!doubtful[t]) return false;
    const a = side(t, 0), b = side(t, 1), c = side(t, 2);
    short[t] = c <= a && c <= b ? 2 : b <= a ? 1 : 0;
    return bothLong(t, (o) => o >= 0 && fold(o, t) > AGREE);
  });
  for (const t of strips) strip[t] = 1;
  for (const waiting = [...strips]; waiting.length;) {
    const t = waiting.pop();
    if (!strip[t] || bothLong(t, (o) => !doubtful[o] || strip[o])) continue;
    strip[t] = 0;
    for (let k = 0; k < 3; k++) { const o = beside[t * 3 + k]; if (o >= 0 && strip[o]) waiting.push(o); }
  }
  for (const t of strips) if (strip[t]) doubtful[t] = 0;
  const mend = (list) => {
    for (const t of list) {
      if (!doubtful[t]) continue;
      let best = -1, length = 0;
      for (let k = 0; k < 3; k++) {
        const o = beside[t * 3 + k];
        if (o < 0 || doubtful[o]) continue;
        const l = side(t, k);
        if (l > length) { length = l; best = o; }
      }
      if (best < 0) continue;
      take(t, best);
      doubtful[t] = 0;
    }
  };
  for (let pass = 0; pass < 3; pass++) { mend(needles); mend(slivers); }
  // So does a low triangle folded against one neighbour while another neighbour is not folded against that one.
  const spike = (t) => {
    for (let k = 0; k < 3; k++) {
      const a = beside[t * 3 + k];
      if (a < 0 || fold(a, t) >= CREASE) continue;
      for (let j = 0; j < 3; j++) { const b = beside[t * 3 + j]; if (b >= 0 && b !== a && fold(a, b) > CREASE) return true; }
    }
    return false;
  };
  const unsure = low.filter((t) => !sure[t]);
  for (let pass = 0; pass < 4; pass++) {
    const spikes = unsure.filter(spike);
    for (const t of spikes) doubtful[t] = 1;
    mend(spikes);
  }
}

/** The edges by what they are in the drawing. */
function lines(points, faceNormal, edges) {
  const feature = [], curved = [];
  let open = false;
  for (let e = 0; e < edges.length; e += 4) {
    if (edges[e + 3] < 0) { open = true; feature.push(e); continue; }
    const fold = product(faceNormal, edges[e + 2], edges[e + 3]);
    if (fold < CREASE) feature.push(e); else if (fold <= FLAT) curved.push(e);
  }
  dropLoose(points, edges, feature, curved);
  return { open, feature, curved };
}

/** The triangles in groups that lie in one plane. */
function planes(faceNormal, edges, n) {
  const flat = new Groups(n);
  for (let e = 0; e < edges.length; e += 4) if (edges[e + 3] >= 0 && product(faceNormal, edges[e + 2], edges[e + 3]) > FLAT) flat.join(edges[e + 2], edges[e + 3]);
  return flat;
}

/** Moves the short lines with a loose end to the curved ones: the edges of a solid close, so they are leftovers of the mesher. */
function dropLoose(points, edges, feature, curved) {
  const count = points.length / 3, chain = new Groups(count), many = new Uint32Array(count), length = new Float64Array(count), loose = new Uint8Array(count);
  const size = new THREE.Box3().setFromArray(points).getSize(new THREE.Vector3()).length();
  for (const e of feature) {
    chain.join(edges[e], edges[e + 1]);
    many[edges[e]]++; many[edges[e + 1]]++;
  }
  let any = false;
  for (let v = 0; v < count; v++) if (many[v] === 1) { any = true; loose[chain.find(v)] = 1; }
  if (!any) return;
  for (const e of feature) {
    const a = edges[e] * 3, b = edges[e + 1] * 3;
    length[chain.find(edges[e])] += Math.sqrt(square(points[a] - points[b], points[a + 1] - points[b + 1], points[a + 2] - points[b + 2]));
  }
  let kept = 0;
  for (const e of feature) {
    const c = chain.find(edges[e]);
    if (edges[e + 3] >= 0 && loose[c] && length[c] < size * SCRAP) curved.push(e); else feature[kept++] = e;
  }
  feature.length = kept;
}

/** The numbers below n in groups, each with one of its own numbers as its name. */
class Groups {
  constructor(n) {
    this.parent = new Uint32Array(n);
    for (let i = 0; i < n; i++) this.parent[i] = i;
  }

  /** The name of the group of i. */
  find(i) {
    const { parent } = this;
    while (parent[i] !== i) { parent[i] = parent[parent[i]]; i = parent[i]; }
    return i;
  }

  /** Make the groups of a and b one. */
  join(a, b) { this.parent[this.find(a)] = this.find(b); }

  /** The sum of the values of each group, at its name. */
  sums(values) {
    const all = new Float32Array(values.length);
    for (let i = 0; i < values.length; i++) all[this.find(i)] += values[i];
    return all;
  }
}
