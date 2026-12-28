// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// A scene of thousands of parts as some hundreds, so that a browser can draw it: parts between which the file makes no
// difference become one.
import * as THREE from '../vendor/three/build/three.module.js';
import { mergeGeometries } from '../vendor/three/examples/jsm/utils/BufferGeometryUtils.js';

/**
 * Joins the parts that have the same name, the same material and the same extras: the studs of one wall, say.
 * @param {{ node: THREE.Object3D, mesh: THREE.Mesh, edges: THREE.LineSegments, id: string }[]} found
 * @param {string} [by] the name of one of the extras: then all parts of one material for which it is the same become one, and it is all that is left of their extras
 * @returns the same with fewer entries; `name` says how many parts there are in one of several, and `count` is that number
 */
export function join(found, by) {
  const groups = new Map();
  for (const f of found) {
    const key = JSON.stringify(by ? [f.node.userData[by], f.mesh.material.uuid, !!f.edges] : [f.id, f.mesh.material.uuid, !!f.edges, f.node.userData]);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(f);
  }
  return [...groups.values()].map((members) => {
    const [first] = members, count = members.length;
    if (by) first.node.userData = { [by]: first.node.userData[by] };
    if (count === 1) return { ...first, name: first.id, count };
    // It stands along the axes of the scene, however its first part is turned, or the box around all of them would be too large.
    const matrixWorld = new THREE.Matrix4().copyPosition(first.node.matrixWorld), back = matrixWorld.clone().invert(), all = (of) => merged(members.map((f) => [of(f).geometry, back.clone().multiply(f.node.matrixWorld)]), first.id);
    return {
      ...first, name: `${first.id} × ${count}`, count, node: { matrixWorld, userData: first.node.userData },
      mesh: { geometry: all((f) => f.mesh), material: first.mesh.material }, edges: first.edges && { geometry: all((f) => f.edges) },
    };
  });
}

/** Geometries at their places, as one. Their faces stay apart: each has a number of its own. */
function merged(places, id) {
  let faces = 0;
  const geometry = mergeGeometries(places.map(([geometry, matrix]) => {
    if (matrix.determinant() < 0) throw new Error(`${id} is mirrored. Only parts that are moved or turned can be joined.`);
    const own = geometry.clone().applyMatrix4(matrix), numbers = own.getAttribute('_face');
    if (numbers) {
      const next = Float32Array.from({ length: numbers.count }, (_, i) => numbers.getX(i) + faces);
      own.setAttribute('_face', new THREE.BufferAttribute(next, 1));
      faces = next.reduce((most, n) => Math.max(most, n), faces) + 1;
    }
    return own;
  }));
  if (!geometry) throw new Error(`The parts of ${id} cannot be joined: their data differ.`);
  return geometry;
}
