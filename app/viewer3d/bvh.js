// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The search in the triangles of a part: what a ray hits first, and where a plane cuts.
import * as THREE from '../vendor/three/build/three.module.js';

const LEAF = 6; // triangles; a box with no more is not divided

/**
 * Boxes within boxes over the triangles of a part, each divided at the middle of its longest side. The large boxes take
 * the time, so a scene is shown before they are divided: `finish` does it while nothing else is to do, and a search that
 * comes first divides the boxes on its way.
 */
export class BVH {
  /** @param {{ points: Float32Array, vertex: Uint32Array, faceNormal: Float32Array }} topology as `buildTopology` gives it */
  constructor({ points, vertex, faceNormal }) {
    const n = vertex.length / 3, bounds = new Float32Array(n * 6);
    for (let t = 0; t < n; t++) {
      const p = vertex[t * 3] * 3, q = vertex[t * 3 + 1] * 3, r = vertex[t * 3 + 2] * 3;
      for (let k = 0; k < 3; k++) {
        const u = points[p + k], v = points[q + k], w = points[r + k], low = u < v ? u : v, high = u < v ? v : u;
        bounds[t * 6 + k] = low < w ? low : w;
        bounds[t * 6 + 3 + k] = high > w ? high : w;
      }
    }
    Object.assign(this, { points, vertex, faceNormal, bounds, order: new Uint32Array(n), stack: new Uint32Array(256) }); // bounds: lowest and highest corner of each triangle, until all boxes are divided
    for (let t = 0; t < n; t++) this.order[t] = t;
    this.boxes = new Float32Array(6 * 64); // six numbers per box: its lowest corner, its highest
    this.nodes = new Uint32Array(2 * 64);  // two: its first child and 0, or its first place in `order` and the number of its triangles
    this.count = 0;
    this.looked = 0; // the boxes before this one are divided, or leaves
    this._add(0, n);
  }

  /**
   * Divide the boxes that no search has come to, the large ones first, until `enough()` is true.
   * @returns {boolean} whether all are divided
   */
  finish(enough) {
    if (!this.bounds) return true;
    for (; this.looked < this.count; this.looked++) {
      if (this.nodes[this.looked * 2 + 1] <= LEAF) continue;
      if (enough()) return false;
      this._divide(this.looked);
    }
    this.bounds = null;
    this.boxes = this.boxes.slice(0, this.count * 6); // without the room for more
    this.nodes = this.nodes.slice(0, this.count * 2);
    return true;
  }

  /** A new box around the triangles from one place in `order` to another. */
  _add(from, to) {
    const { bounds, order } = this, node = this.count++;
    if (node * 2 === this.nodes.length) {
      this.nodes = larger(this.nodes);
      this.boxes = larger(this.boxes);
    }
    let x0 = Infinity, y0 = Infinity, z0 = Infinity, x1 = -Infinity, y1 = -Infinity, z1 = -Infinity;
    for (let i = from; i < to; i++) {
      const b = order[i] * 6;
      if (bounds[b] < x0) x0 = bounds[b];
      if (bounds[b + 1] < y0) y0 = bounds[b + 1];
      if (bounds[b + 2] < z0) z0 = bounds[b + 2];
      if (bounds[b + 3] > x1) x1 = bounds[b + 3];
      if (bounds[b + 4] > y1) y1 = bounds[b + 4];
      if (bounds[b + 5] > z1) z1 = bounds[b + 5];
    }
    this.boxes.set([x0, y0, z0, x1, y1, z1], node * 6);
    this.nodes[node * 2] = from;
    this.nodes[node * 2 + 1] = to - from;
  }

  /** Divide a box that has too many triangles for a leaf. */
  _divide(node) {
    const { bounds, order } = this, from = this.nodes[node * 2], to = from + this.nodes[node * 2 + 1];
    // Twice the middle of each triangle is the sum of its bounds.
    let x0 = Infinity, y0 = Infinity, z0 = Infinity, x1 = -Infinity, y1 = -Infinity, z1 = -Infinity;
    for (let i = from; i < to; i++) {
      const b = order[i] * 6, x = bounds[b] + bounds[b + 3], y = bounds[b + 1] + bounds[b + 4], z = bounds[b + 2] + bounds[b + 5];
      if (x < x0) x0 = x;
      if (x > x1) x1 = x;
      if (y < y0) y0 = y;
      if (y > y1) y1 = y;
      if (z < z0) z0 = z;
      if (z > z1) z1 = z;
    }
    const x = x1 - x0, y = y1 - y0, z = z1 - z0, axis = x >= y && x >= z ? 0 : y >= z ? 1 : 2, middle = (axis === 0 ? x0 + x1 : axis === 1 ? y0 + y1 : z0 + z1) / 2;
    let mid = from;
    for (let i = from; i < to; i++) {
      const t = order[i], b = t * 6 + axis;
      if (bounds[b] + bounds[b + 3] < middle) { order[i] = order[mid]; order[mid++] = t; }
    }
    if (mid === from || mid === to) mid = (from + to) >> 1; // all in one place
    this.nodes[node * 2] = this.count;
    this.nodes[node * 2 + 1] = 0;
    this._add(from, mid);
    this._add(mid, to);
  }

  /** First triangle on the ray between the distances `near` and `far` (in lengths of `d`), or null. */
  raycast(o, d, near, far) {
    const { points, vertex, order, stack } = this;
    const ox = o.x, oy = o.y, oz = o.z, dx = d.x, dy = d.y, dz = d.z;
    const ix = 1 / dx, iy = 1 / dy, iz = 1 / dz;
    let hit = -1, back = false, top = 0;
    stack[top++] = 0;
    while (top) {
      const node = stack[--top], b = node * 6;
      let { boxes, nodes } = this; // others when a division has made them larger
      let lo = near, hi = far;
      let p = (boxes[b] - ox) * ix, q = (boxes[b + 3] - ox) * ix;
      lo = Math.max(lo, Math.min(p, q)); hi = Math.min(hi, Math.max(p, q));
      p = (boxes[b + 1] - oy) * iy; q = (boxes[b + 4] - oy) * iy;
      lo = Math.max(lo, Math.min(p, q)); hi = Math.min(hi, Math.max(p, q));
      p = (boxes[b + 2] - oz) * iz; q = (boxes[b + 5] - oz) * iz;
      lo = Math.max(lo, Math.min(p, q)); hi = Math.min(hi, Math.max(p, q));
      if (lo > hi * 1.0000004 + 1e-9) continue;
      if (nodes[node * 2 + 1] > LEAF) { this._divide(node); ({ boxes, nodes } = this); }
      const first = nodes[node * 2], many = nodes[node * 2 + 1];
      if (!many) {
        // The child on the near side of the split is visited first.
        const l = first * 6, r = l + 6;
        const towards = (boxes[r] + boxes[r + 3] - boxes[l] - boxes[l + 3]) * dx + (boxes[r + 1] + boxes[r + 4] - boxes[l + 1] - boxes[l + 4]) * dy
          + (boxes[r + 2] + boxes[r + 5] - boxes[l + 2] - boxes[l + 5]) * dz;
        if (towards > 0) { stack[top++] = first + 1; stack[top++] = first; } else { stack[top++] = first; stack[top++] = first + 1; }
        continue;
      }
      for (let i = first; i < first + many; i++) {
        const t = order[i] * 3, a = vertex[t] * 3, v = vertex[t + 1] * 3, w = vertex[t + 2] * 3;
        const ax = points[a], ay = points[a + 1], az = points[a + 2];
        const ux = points[v] - ax, uy = points[v + 1] - ay, uz = points[v + 2] - az;
        const vx = points[w] - ax, vy = points[w + 1] - ay, vz = points[w + 2] - az;
        const px = dy * vz - dz * vy, py = dz * vx - dx * vz, pz = dx * vy - dy * vx;
        const det = ux * px + uy * py + uz * pz;
        if (det === 0) continue;
        const inv = 1 / det, sx = ox - ax, sy = oy - ay, sz = oz - az;
        const m = (sx * px + sy * py + sz * pz) * inv;
        if (m < -1e-6 || m > 1.000001) continue;
        const qx = sy * uz - sz * uy, qy = sz * ux - sx * uz, qz = sx * uy - sy * ux;
        const n = (dx * qx + dy * qy + dz * qz) * inv;
        if (n < -1e-6 || m + n > 1.000001) continue;
        const s = (vx * qx + vy * qy + vz * qz) * inv;
        if (s > near && s < far) { far = s; hit = t / 3; back = det < 0; }
      }
    }
    if (hit < 0) return null;
    const f = hit * 3;
    return { distance: far, triangle: hit, back, normal: new THREE.Vector3(this.faceNormal[f], this.faceNormal[f + 1], this.faceNormal[f + 2]) };
  }

  /**
   * The segments where the plane n·p = d cuts the triangles, each with the material on the same side.
   * @returns {{ line: number[], from: number[] }} line: 6 numbers per segment; from: 3 per segment, the
   *   edge of the mesh its start lies on, that of its end, and the triangle
   */
  slice(n, d) {
    const { points, vertex, order, stack } = this, side = [0, 0, 0], count = points.length / 3, line = [], from = [];
    let top = 0;
    stack[top++] = 0;
    while (top) {
      const node = stack[--top], b = node * 6, { boxes } = this;
      let low = -d, high = -d;
      for (let k = 0; k < 3; k++) {
        const c = n.getComponent(k), p = c * boxes[b + k], q = c * boxes[b + 3 + k];
        low += Math.min(p, q);
        high += Math.max(p, q);
      }
      if (low > 0 || high < 0) continue;
      if (this.nodes[node * 2 + 1] > LEAF) this._divide(node);
      const { nodes } = this, first = nodes[node * 2], many = nodes[node * 2 + 1];
      if (!many) { stack[top++] = first; stack[top++] = first + 1; continue; }
      for (let i = first; i < first + many; i++) {
        const t = order[i] * 3;
        for (let k = 0; k < 3; k++) { const v = vertex[t + k] * 3; side[k] = n.x * points[v] + n.y * points[v + 1] + n.z * points[v + 2] - d; }
        // Of the three sides two are cut, or none. The segment starts where the way around the triangle leaves the kept side.
        const out = [0, 1, 2].findIndex((k) => side[k] >= 0 && side[(k + 1) % 3] < 0);
        if (out < 0) continue;
        for (const k of [out, [0, 1, 2].findIndex((k) => side[k] < 0 && side[(k + 1) % 3] >= 0)]) {
          // From the lower point number, so that both triangles at an edge give the same place.
          const l = (k + 1) % 3, turn = vertex[t + k] > vertex[t + l], a = turn ? l : k, b = turn ? k : l;
          const v = vertex[t + a] * 3, w = vertex[t + b] * 3, s = side[a] / (side[a] - side[b]);
          for (let c = 0; c < 3; c++) line.push(points[v + c] + (points[w + c] - points[v + c]) * s);
          from.push(vertex[t + a] * count + vertex[t + b]);
        }
        from.push(t / 3);
      }
    }
    return { line, from };
  }
}

/** A copy with room for twice as many numbers. */
function larger(list) {
  const all = new list.constructor(list.length * 2);
  all.set(list);
  return all;
}
