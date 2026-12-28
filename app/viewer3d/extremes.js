// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The points of a part that reach the furthest, in directions all around: enough of them to know its size in any view.
import * as THREE from '../vendor/three/build/three.module.js';

const V3 = THREE.Vector3;
const WAYS = 48;     // directions, spread evenly
const LOOKED = 2000; // corners of the part looked at, at the most: each one lies on the part, so none is wrong
const known = new WeakMap();
const ways = Array.from({ length: WAYS }, (_, i) => {
  const z = 1 - (2 * i + 1) / WAYS, a = i * Math.PI * (3 - Math.sqrt(5)), r = Math.sqrt(1 - z * z);
  return [r * Math.cos(a), r * Math.sin(a), z];
});

/** @returns {THREE.Vector3[]} in the coordinates of the part, to read only */
export function extremes(part) {
  if (!known.has(part)) known.set(part, find(part.topology.points));
  return known.get(part);
}

function find(points) {
  const step = 3 * Math.ceil(points.length / 3 / LOOKED), far = new Float64Array(WAYS).fill(-Infinity), at = new Uint32Array(WAYS);
  for (let i = 0; i < points.length; i += step) {
    ways.forEach(([x, y, z], w) => {
      const d = points[i] * x + points[i + 1] * y + points[i + 2] * z;
      if (d > far[w]) { far[w] = d; at[w] = i; }
    });
  }
  return [...new Set(at)].map((i) => new V3().fromArray(points, i));
}
