// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Where the parts go when the assembly is pulled apart. First each one goes the way on which it is taken out, until it is
// clear of the others. Then they spread, until in the view from the corner none lies in front of another. When the parts
// are seen larger with the end of this stack beside its beginning, it goes there in between.
import * as THREE from '../vendor/three/build/three.module.js';
import { Sheet } from './sheet.js';
import { takeOff } from './takeoff.js';

const V3 = THREE.Vector3;
const GAP = 0.03;  // of the size of the assembly, between two parts that were beside each other
const LARGE = 4.5; // times the assembled parts: the picture may grow so far when that lets every part be seen whole
const TIGHT = 3;   // times: otherwise it grows only so far, and parts lie in front of others
const LARGER = 0.75; // of the picture of one stack: so much smaller that of two has to be, as one is easier to follow
const FREE = 0.6;  // times their distance from the middle, for parts that stand free
const TRIALS = 6;  // to find how far they can spread then

/**
 * The path of each part, as movements one after the other; all parts have as many. It takes up to a second or two, so it
 * is a generator that yields every few milliseconds: run it to its end at once, or in pieces.
 * @param {{ box: THREE.Box3, part: { bvh, topology }, matrix: THREE.Matrix4 }[]} parts at their assembled places
 * @param {number} shape width to height of the room in the picture
 * @param {{ plan?: object, sheet?: Sheet }} known what was found for these parts for another shape; filled when it is empty
 * @returns {Generator<void, THREE.Vector3[][]>} per part its movements, in mm
 */
export function* explosion(parts, shape, known = {}) {
  if (parts.length < 2) return parts.map(() => [new V3()]);
  if (!known.plan) {
    const plan = yield* takeOff(parts), sheet = known.sheet = new Sheet(plan.size, plan.middle);
    for (const p of parts) { sheet.add(p); yield; }
    known.plan = { ...plan, steps: plan.steps.flatMap((step) => sheet.apart(step.group, plan.near).map((group) => ({ ...step, group })).reverse()) };
  }
  const { plan, sheet } = known;
  sheet.shape = shape;
  const whole = sheet.grown(parts.map(() => new V3())), { places: near, late } = yield* layOut(plan, sheet, 0), { places: far, beside } = yield* spread(plan, sheet, whole);
  const legs = near.map((place, p) => { const way = place.clone().sub(late[p]); return [way, ...(beside ? [beside[p]] : []), far[p].clone().sub(way)]; });
  if (beside) for (const [, aside, then] of legs) then.sub(aside);
  // Parts that stand free, side by side, have nowhere to go: they only move away from the middle.
  if (legs.every((leg) => leg.every((v) => v.length() < GAP * plan.size))) return parts.map(({ box }) => [box.getCenter(new V3()).sub(plan.middle).multiplyScalar(FREE)]);
  return legs;
}

/**
 * The places at which every part is seen whole or, when that takes too much room, more of it than when they are only clear.
 * @returns {{ places: THREE.Vector3[], beside?: THREE.Vector3[] }} beside: how far each part goes with the end of the stack
 */
function* spread(plan, sheet, whole) {
  const { places } = yield* layOut(plan, sheet, Infinity);
  if (places.every((v) => v.length() < GAP * plan.size)) return { places };
  const two = yield* divided(plan, sheet, places), one = sheet.grown(places), other = sheet.grown(two.places);
  if (Math.min(one, other) <= whole * LARGE) return other < one * LARGER ? two : { places };
  let best = null, low = 0, high = plan.size * LARGE;
  for (let i = 0; i < TRIALS; i++) {
    const most = (low + high) / 2, { places } = yield* layOut(plan, sheet, most);
    if (sheet.grown(places) > whole * TIGHT) high = most; else { low = most; best = places; }
  }
  return { places: best ?? (yield* layOut(plan, sheet, 0)).places };
}

/**
 * The places of the parts, found from the one that stays outwards.
 * @param {number} most mm that a part goes on until nothing lies on it
 * @returns {{ places: THREE.Vector3[], late: THREE.Vector3[] }} late: the share of the way that has to wait for others
 */
function* layOut({ low, size, base, steps }, sheet, most) {
  const places = low.map(() => new V3()), late = low.map(() => new V3());
  sheet.clear();
  sheet.put([base], places[base]);
  for (const { group, way, back, holder, waits } of steps.toReversed()) {
    const place = new V3(), wait = new V3();
    // What lies on another part goes along with it, and leaves it on its own way.
    if (holder !== null) for (const [own, of] of [[place, places], [wait, late]]) own.copy(of[holder]).addScaledVector(way, -of[holder].dot(way));
    const least = Math.max(0, ...back.map(({ to, by }) => places[to].dot(way) + by + GAP * size));
    const far = sheet.place(group, place, way, least, most);
    if (waits) wait.addScaledVector(way, far);
    for (const p of group) { places[p].copy(place); late[p].copy(wait); }
    yield;
  }
  return { places, late };
}

/** The stack in two, its end beside its beginning, divided where the picture gets the smallest. */
function* divided({ axis, low, steps }, sheet, places) {
  const level = low.map((v, p) => v + places[p].dot(axis)), none = new V3();
  // What leaves to the side stays with the part from which it goes.
  for (const { group, way, holder } of steps.toReversed()) if (holder !== null && Math.abs(way.dot(axis)) < 0.99) for (const p of group) level[p] = level[holder];
  const all = [...low.keys()];
  let best = { places, beside: places.map(() => none) }, least = sheet.grown(places);
  for (const cut of new Set(level)) {
    const upper = all.filter((p) => level[p] >= cut), lower = all.filter((p) => level[p] < cut);
    if (!lower.length) continue;
    for (const side of [-1, 1]) {
      const by = sheet.beside(upper, lower, places, axis, side), tried = places.map((place, p) => (level[p] >= cut ? place.clone().add(by) : place)), grown = sheet.grown(tried);
      if (grown >= least) continue;
      const aside = by.clone().addScaledVector(axis, -by.dot(axis));
      least = grown;
      best = { places: tried, beside: level.map((v) => (v >= cut ? aside : none)) };
    }
    yield;
  }
  return best;
}
