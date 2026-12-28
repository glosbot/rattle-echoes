// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The order in which parts that are seen through are drawn: what lies behind first. It is found from their boxes alone,
// and changes, while the view turns, only where two parts do not cover each other: nothing flickers.

const EPSILON = 1e-4; // mm two boxes may reach into each other and still count as beside each other

/** Which of two boxes has to be drawn first: below 0 the first one, above 0 the second one, 0 when it does not matter. `eye`: as `fromBack`. */
function before(a, b, { position, towards }) {
  let vote = 0, least = -Infinity, nearest = 0;
  for (const k of ['x', 'y', 'z']) {
    const above = b.min[k] - a.max[k], below = a.min[k] - b.max[k], gap = Math.max(above, below);
    const between = above > below ? (a.max[k] + b.min[k]) / 2 : (a.min[k] + b.max[k]) / 2; // where a plane parts them best
    const high = Math.sign(position ? position[k] - between : towards[k]); // the eye is on the side of the larger coordinates
    const side = above > below ? -high : high; // 1: on the side of a, so b is behind and first
    if (gap >= -EPSILON) {
      if (side && vote && side !== vote) return 0; // from here neither covers the other
      vote ||= side;
    } else if (gap > least) { least = gap; nearest = side; }
  }
  if (vote) return vote;
  // They reach into each other. What lies inside another part is behind the walls of that part that are seen.
  if (a.containsBox(b)) return 1;
  if (b.containsBox(a)) return -1;
  return nearest;
}

/**
 * @param {THREE.Box3[]} boxes
 * @param {{ position: THREE.Vector3 } | { towards: THREE.Vector3 }} eye its place, or without perspective the direction to it
 * @param {(a: number, b: number) => boolean} meet whether two of them cover each other in the picture
 * @returns {number[]} their numbers from the back to the front
 */
export function fromBack(boxes, eye, meet = () => true) {
  const middle = eye.position?.clone(), far = boxes.map((box) => { const c = box.min.clone().add(box.max).multiplyScalar(0.5); return middle ? c.distanceTo(middle) : -c.dot(eye.towards); });
  const over = boxes.map(() => []), waits = boxes.map(() => 0); // the parts that come after each one; and how many it waits for
  for (let a = 0; a < boxes.length; a++) for (let b = a + 1; b < boxes.length; b++) {
    const first = meet(a, b) ? before(boxes[a], boxes[b], eye) : 0;
    if (first < 0) { over[a].push(b); waits[b]++; } else if (first > 0) { over[b].push(a); waits[a]++; }
  }
  const left = new Set(boxes.keys()), out = [];
  while (left.size) {
    let next = -1;
    // When parts cover each other in a ring no order is right for all: then the farthest one is as good as any.
    for (const i of left) if (next < 0 || (waits[i] < 1) - (waits[next] < 1) > 0 || (waits[i] < 1 === waits[next] < 1 && far[i] > far[next])) next = i;
    left.delete(next);
    out.push(next);
    for (const i of over[next]) waits[i]--;
  }
  return out;
}
