// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The order in which an assembly is taken apart, and the way on which each part leaves it.
import * as THREE from '../vendor/three/build/three.module.js';
import { blocks, waysOut } from './blocks.js';

const V3 = THREE.Vector3;
const HARD = 15;     // times the size of the assembly: what it costs to pull a part through others that stop it with all of its surface
const ASIDE = 1.5;   // times the distance: what a way costs that is not that of most parts
const BASES = 3;     // of the largest parts are tried as the one that stays
const NEAR = 0.01;   // of the size of the assembly: parts that are nearer than this are beside each other
const LEVEL = 0.002; // of the size of the assembly: parts that begin and end so near to each other leave as one layer
const OUTWARDS = 1e-3; // of the distance from the middle: of two ways that are as short the one that leads outwards is taken

/**
 * @param {{ box: THREE.Box3, part: { bvh, topology }, matrix: THREE.Matrix4 }[]} parts at their assembled places
 * @returns {Generator<void, { size: number, middle: THREE.Vector3, near: boolean[][], base: number, axis: THREE.Vector3, low: number[], steps: { group: number[], way: THREE.Vector3, back: { to: number, by: number }[], holder: number|null, waits: boolean }[] }>}
 *   size, mm: the longest side of the assembly; near: which parts are beside each other; base: the part that stays; axis: along which most
 *   parts leave; low, mm: where each part begins along it; steps: from the outside inwards, the parts that
 *   leave together as numbers in `parts`; way: the direction; back: the parts that are still there when they leave, and how
 *   far, in mm, the group goes until it is past each of them; holder: the one of these on which it lies most; waits: parts
 *   that leave another way have to make room first
 */
export function* takeOff(parts) {
  const ways = waysOut(parts), all = parts.reduce((u, p) => u.union(p.box), new THREE.Box3()), size = Math.max(...all.getSize(new V3()).toArray()), middle = all.getCenter(new V3());
  const reach = ways.map((way) => parts.map((p) => reached(p, way)));
  const near = parts.map((p) => { const box = p.box.clone().expandByScalar(NEAR * size); return parts.map((q) => q !== p && box.intersectsBox(q.box)); });
  const plan = { parts, ways, ...(yield* blocks(parts, ways)), near, reach, size, middle };
  const surface = parts.map(({ part }) => part.topology.area.reduce((sum, a) => sum + a, 0));
  const large = [...parts.keys()].sort((a, b) => surface[b] - surface[a]).slice(0, BASES);
  const half = ways.length / 2, leave = new Array(half).fill(0);
  let best = null;
  for (const base of large) {
    for (let axis = 0; axis < half; axis++) {
      const t = yield* trial(plan, base, axis);
      if (!best || t.cost < best.cost) best = t;
    }
  }
  const { base, steps } = best;
  for (const { group, w } of steps) leave[w % half] += group.length;
  const axis = leave.indexOf(Math.max(...leave));
  return { size, middle, near, base, axis: ways[axis], low: reach[axis + half].map((v) => -v), steps: steps.map((step, i) => told(plan, steps, step, i)) };
}

/** How far a part reaches along a way, in mm from the origin. */
function reached({ part: { topology: { points } }, matrix }, way) {
  const d = way.clone().transformDirection(matrix.clone().invert());
  let far = -Infinity;
  for (let i = 0; i < points.length; i += 3) far = Math.max(far, points[i] * d.x + points[i + 1] * d.y + points[i + 2] * d.z);
  return far + new V3().setFromMatrixPosition(matrix).dot(way);
}

/** Take the parts off, always those with the shortest way out, until the base is left; most of them along one axis. */
function* trial({ parts, ways, stops, near, reach, size, middle }, base, axis) {
  const m = ways.length, left = new Set(parts.keys()), steps = [], out = parts.map(({ box }) => box.getCenter(new V3()).sub(middle));
  let cost = 0;
  while (left.size > 1) {
    const found = [];
    for (const p of left) {
      if (p === base) continue;
      let best = null;
      for (let w = 0; w < m; w++) {
        const back = (w + m / 2) % m;
        let hard = 0, far = 0;
        for (const q of left) {
          if (q === p) continue;
          hard += stops[w][p][q];
          if (stops[w][p][q] || stops[back][p][q] || near[p][q]) far = Math.max(far, reach[w][q] + reach[back][p]);
        }
        const c = hard * HARD * size + (w % (m / 2) === axis ? far : far * ASIDE + NEAR * size) - out[p].dot(ways[w]) * OUTWARDS;
        if (!best || c < best.cost) best = { p, w, cost: c };
      }
      found.push(best);
    }
    const first = found.reduce((a, b) => (b.cost < a.cost ? b : a)), { w } = first, back = (w + m / 2) % m, level = LEVEL * size;
    const group = found.filter((f) => f.w === w && f.cost - first.cost < level && Math.abs(reach[w][f.p] - reach[w][first.p]) < level && Math.abs(reach[back][f.p] - reach[back][first.p]) < level).map((f) => f.p);
    for (const p of group) left.delete(p);
    cost += first.cost * group.length;
    steps.push({ group, w, left: [...left] });
    yield;
  }
  return { base, steps, cost };
}

/** A step as `takeOff` gives it. */
function told({ ways, stops, holds, near, reach }, steps, { group, w, left }, i) {
  const m = ways.length, against = (w + m / 2) % m, back = [];
  let holder = null, most = 0;
  for (const q of left) {
    const hold = group.reduce((sum, p) => sum + holds[p][q] + holds[q][p], 0), beside = group.filter((p) => stops[w][p][q] || stops[against][p][q] || near[p][q]);
    if (hold > most) [holder, most] = [q, hold];
    if (beside.length) back.push({ to: q, by: reach[w][q] + Math.max(...beside.map((p) => reach[against][p])) });
  }
  return { group, way: ways[w], back, holder, waits: steps.slice(0, i).some((s) => s.w !== w && s.group.some((q) => group.some((p) => stops[w][p][q]))) };
}
