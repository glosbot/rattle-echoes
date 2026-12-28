// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The pictures that the parts are drawn into: this build, the other build laid over it, and the ghosts.
// Each mesh belongs to one of them. In three.js that is its layer: the place here for faces, for lines after all of these.
import * as THREE from '../vendor/three/build/three.module.js';

export const PASSES = ['main', 'other', 'ghost'];
/** For the mask of a camera: the faces of each pass, and its faces and lines. */
export const FACES = PASSES.map((_, i) => 1 << i), ALL = PASSES.map((_, i) => (1 << i) | (1 << (i + PASSES.length)));

/** Say which pass draws a mesh. `line`: it is drawn, but is no part of the shapes that are compared. */
export function inPass(mesh, pass, line) { mesh.layers.set(line ? pass + PASSES.length : pass); }

/** A scene of the same meshes at the same places, each in the material that is given to it. */
export function again(list, material) {
  const all = new THREE.Scene();
  all.matrixWorldAutoUpdate = false;
  for (const mark of list) {
    const m = new THREE.Mesh(mark.mesh.geometry, material(mark));
    m.matrixWorld.copy(mark.mesh.matrixWorld);
    m.matrixWorldAutoUpdate = false;
    all.children.push(m);
  }
  return all;
}
