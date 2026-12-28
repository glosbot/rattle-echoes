// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The filled face where the section plane cuts a part: a flat shape in the plane, inside the outline of the cut.
import * as THREE from '../vendor/three/build/three.module.js';

/**
 * @param {{ line: number[], from: number[] }} outline as BVH.slice gives it, `line` at its place in the scene
 * @param {number} axis 0, 1 or 2: the axis the plane is across
 * @param {boolean} turned the material is on the other side of the segments
 * @returns {THREE.BufferGeometry|null} null when the outline does not close or runs the wrong way around; empty when
 *   the plane only touches the part
 */
export function cutFace({ line, from }, axis, turned) {
  const starts = new Map(), count = from.length / 3, u = (axis + 1) % 3, v = (axis + 2) % 3;
  for (let i = 0; i < count; i++) {
    const at = starts.get(from[i * 3]);
    if (at) at.push(i); else starts.set(from[i * 3], [i]);
  }
  const rings = [], used = new Uint8Array(count);
  for (let first = 0; first < count; first++) {
    if (used[first]) continue;
    const at = [], points = [];
    for (let i = first; i !== undefined;) {
      used[i] = 1;
      const p = new THREE.Vector2(line[i * 6 + u], line[i * 6 + v]);
      if (!points.length || !p.equals(points.at(-1))) { at.push(i); points.push(p); }
      const end = from[i * 3 + 1];
      i = starts.get(end)?.find((j) => !used[j]);
      if (i === undefined && end !== from[first * 3]) return null;
    }
    while (points.length > 1 && points.at(-1).equals(points[0])) { points.pop(); at.pop(); }
    const area = THREE.ShapeUtils.area(points) * (turned ? -1 : 1);
    if (Math.abs(area) > 1e-6) rings.push({ at, points, area, holes: [] });
  }
  // A ring that runs the other way is a hole in the smallest ring around it.
  const faces = rings.filter((r) => r.area > 0).sort((a, b) => a.area - b.area);
  for (const hole of rings) {
    if (hole.area > 0) continue;
    const around = faces.find((f) => f.area > -hole.area && within(hole.points, f.points));
    if (!around) return null;
    around.holes.push(hole);
  }
  const position = [], index = [];
  for (const { at, points, holes } of faces) {
    const first = position.length / 3;
    for (const i of [at, ...holes.map((h) => h.at)].flat()) position.push(line[i * 6], line[i * 6 + 1], line[i * 6 + 2]);
    for (const triangle of THREE.ShapeUtils.triangulateShape(points, holes.map((h) => h.points))) for (const k of triangle) index.push(first + k);
  }
  if (!index.length && rings.length) return null;
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(position, 3));
  g.setIndex(index);
  return g;
}

/** A hole can touch the ring around it, so one place inside is enough: a corner or the middle of a side. */
function within(hole, ring) { return hole.some((p, i) => inside(p, ring) || inside(p.clone().lerp(hole[(i + 1) % hole.length], 0.5), ring)); }

function inside(p, ring) {
  let within = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const a = ring[i], b = ring[j];
    if (a.y > p.y !== b.y > p.y && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) within = !within;
  }
  return within;
}
