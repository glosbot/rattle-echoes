// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The picture of the parts from the corner, as the view "iso" shows them, to see which one would lie on another there.
import * as THREE from '../vendor/three/build/three.module.js';

const V3 = THREE.Vector3;
const EYE = new V3(1, -1, 1).normalize(), RIGHT = new V3(1, 1, 0).normalize(), UP = EYE.clone().cross(RIGHT);
const CELLS = 140; // along the size of the assembly
const WIDE = 4096; // cells of the sheet in both directions, its middle at the origin
const ROOM = 3;    // cells that stay free around a part
const FAR = 12;    // times the size of the assembly: no part goes further on to a free place
const ASIDE = 0.15; // of the size of the assembly, between two stacks
const COVERED = 0.1, MEETING = 0.5; // of a part: so much of it may lie behind one that goes with it, and behind one beside it

export class Sheet {
  /** @param {number} size of the assembly, mm @param {THREE.Vector3} middle of it: it stands in the middle of the sheet */
  constructor(size, middle) {
    this.cell = size / CELLS;
    this.size = size;
    this.middle = middle;
    this.full = new Uint8Array(WIDE * WIDE); // 1 where parts lie, and in the room around them
    this.shape = 1; // width to height of the room for the picture
    this.cells = []; // of each part { i, j }: to the right and up, whole numbers; and their box
  }

  /** Take a next part, as it stands in the assembly. */
  add({ part: { topology: { points, vertex } }, matrix }) {
    const e = matrix.elements, n = points.length / 3, x = new Float32Array(n), y = new Float32Array(n), cells = new Set(), mark = (i, j) => cells.add((j + WIDE / 2) * WIDE + i + WIDE / 2);
    const row = (d) => [0, 4, 8, 12].map((k) => (e[k] * d.x + e[k + 1] * d.y + e[k + 2] * d.z - (k === 12 ? this.middle.dot(d) : 0)) / this.cell), r = row(RIGHT), u = row(UP);
    for (let k = 0; k < n; k++) {
      const a = points[k * 3], b = points[k * 3 + 1], c = points[k * 3 + 2];
      x[k] = r[0] * a + r[1] * b + r[2] * c + r[3];
      y[k] = u[0] * a + u[1] * b + u[2] * c + u[3];
      mark(Math.round(x[k]), Math.round(y[k]));
    }
    for (let t = 0; t < vertex.length; t += 3) {
      const a = vertex[t], b = vertex[t + 1], c = vertex[t + 2], right = Math.floor(Math.max(x[a], x[b], x[c]));
      for (let i = Math.ceil(Math.min(x[a], x[b], x[c])); i <= right; i++) {
        let low = Infinity, high = -Infinity;
        for (const [p, q] of [[a, b], [b, c], [c, a]]) {
          if ((x[p] - i) * (x[q] - i) > 0 || x[p] === x[q]) continue;
          const v = y[p] + (y[q] - y[p]) * (i - x[p]) / (x[q] - x[p]);
          low = Math.min(low, v);
          high = Math.max(high, v);
        }
        for (let j = Math.ceil(low); j <= high; j++) mark(i, j);
      }
    }
    const i = Int16Array.from(cells, (c) => c % WIDE - WIDE / 2), j = Int16Array.from(cells, (c) => Math.floor(c / WIDE) - WIDE / 2);
    this.cells.push({ i, j, box: [i.reduce((a, b) => Math.min(a, b)), i.reduce((a, b) => Math.max(a, b)), j.reduce((a, b) => Math.min(a, b)), j.reduce((a, b) => Math.max(a, b))] });
  }

  /**
   * Some parts that lie as they do in the assembly, in groups in which none covers much of another one.
   * @param {boolean[][]} near `[p][q]`: whether two parts are beside each other; such ones may cover more where they meet
   */
  apart(group, near) {
    const lists = [], places = new Map(group.map((p) => { const { i, j } = this.cells[p]; return [p, new Set(Array.from(i, (v, k) => j[k] * WIDE + v))]; }));
    const free = (p, q) => {
      const [few, many] = [places.get(p), places.get(q)].sort((x, y) => x.size - y.size);
      let both = 0;
      for (const c of few) if (many.has(c)) both++;
      return both <= few.size * (near[p][q] ? MEETING : COVERED);
    };
    for (const p of group) {
      const list = lists.find((l) => l.every((q) => free(p, q)));
      if (list) list.push(p); else lists.push([p]);
    }
    return lists;
  }

  _right(to) { return Math.round(to.dot(RIGHT) / this.cell); }

  _up(to) { return Math.round(to.dot(UP) / this.cell); }

  clear() { this.full.fill(0); }

  /** Some parts that were moved by `to` lie here. */
  put(group, to) {
    const x = this._right(to), y = this._up(to);
    for (const p of group) {
      const { i, j } = this.cells[p];
      for (let k = 0; k < i.length; k++) {
        const a = i[k] + x + WIDE / 2, b = j[k] + y + WIDE / 2;
        if (a < ROOM || b < ROOM || a >= WIDE - ROOM || b >= WIDE - ROOM) continue;
        for (let c = b - ROOM; c <= b + ROOM; c++) this.full.fill(1, c * WIDE + a - ROOM, c * WIDE + a + ROOM + 1);
      }
    }
  }

  /** Whether some parts, moved by `to`, lie on no other. */
  _free(group, to) {
    const x = this._right(to) + WIDE / 2, y = this._up(to) + WIDE / 2;
    for (const p of group) {
      const { i, j } = this.cells[p];
      for (let k = 0; k < i.length; k++) {
        const a = i[k] + x, b = j[k] + y;
        if (a >= 0 && b >= 0 && a < WIDE && b < WIDE && this.full[b * WIDE + a]) return false;
      }
    }
    return true;
  }

  /**
   * Move some parts from `to` along a way, at least by `least`, and on by up to `most` until they lie on no other.
   * @returns {number} how far they went, in mm; `to` is their new place
   */
  place(group, to, way, least, most) {
    const step = this.cell / Math.hypot(way.dot(UP), way.dot(RIGHT)), end = least + Math.min(most, this.size * FAR), from = to.clone();
    let far = least;
    while (!this._free(group, to.copy(from).addScaledVector(way, far))) {
      if (far + step > end) { if (most === Infinity) far = least; break; }
      far += step;
    }
    this.put(group, to.copy(from).addScaledVector(way, far));
    return far;
  }

  /**
   * How some parts move so that they lie beside others, their middles at the same height along an axis.
   * @param {number} side 1 or -1, on which one
   */
  beside(some, others, places, axis, side) {
    const across = axis.clone().cross(EYE).normalize().multiplyScalar(side), scale = Math.hypot(axis.dot(RIGHT), axis.dot(UP));
    const along = [axis.dot(RIGHT) / scale, axis.dot(UP) / scale], away = [across.dot(RIGHT), across.dot(UP)];
    const a = this._reach(some, places, along), b = this._reach(others, places, along), c = this._reach(some, places, away), d = this._reach(others, places, away);
    return axis.clone().multiplyScalar((b[0] + b[1] - a[0] - a[1]) / 2 * this.cell / scale).addScaledVector(across, (d[1] - c[0] + ASIDE * CELLS) * this.cell);
  }

  /** From where to where some parts reach in a direction of the picture, in cells. */
  _reach(group, places, [x, y]) {
    let low = Infinity, high = -Infinity;
    for (const p of group) {
      const { i, j } = this.cells[p], by = this._right(places[p]) * x + this._up(places[p]) * y;
      for (let k = 0; k < i.length; k++) { const v = i[k] * x + j[k] * y + by; if (v < low) low = v; if (v > high) high = v; }
    }
    return [low, high];
  }

  /** How large the picture of all parts is, in cells: its height, or what its width asks for. */
  grown(places) {
    const [left, right, low, high] = this.cells.reduce((u, { box }, p) => joined(u, box, this._right(places[p]), this._up(places[p])), NONE);
    return Math.max((right - left) / this.shape, high - low);
  }
}

const NONE = [Infinity, -Infinity, Infinity, -Infinity]; // left, right, low, high
const joined = (a, b, x = 0, y = 0) => [Math.min(a[0], b[0] + x), Math.max(a[1], b[1] + x), Math.min(a[2], b[2] + y), Math.max(a[3], b[3] + y)];
