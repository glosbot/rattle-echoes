// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Parts that stand elsewhere than the scene has them, as joints move them.
import * as THREE from '../vendor/three/build/three.module.js';

import { sizeKept } from './scene.js';

export class Pose {
  /**
   * @param {Record<string, number[]>} matrices id of a part -> 16 numbers, row by row
   * @param {boolean} by they are movements from where the scene has the part, not places
   */
  constructor(matrices, by) {
    this.by = by;
    this.matrices = new Map(Object.entries(matrices).map(([id, m]) => [id, new THREE.Matrix4().set(...m)]));
    for (const [id, matrix] of this.matrices) sizeKept(matrix, id);
  }

  /** The parts that it names. */
  get ids() { return [...this.matrices.keys()]; }

  /**
   * Where it has a part: its matrix from the axes of the part to the scene.
   * @param {object} o a part of the viewer; `scene`: its matrix in the scene
   * @param {object} [twin] the same body in the main build, when `o` belongs to the other one: it moves as that does
   */
  place(o, twin) {
    const own = this.matrices.get(o.id), matrix = own ?? (twin && this.matrices.get(twin.id));
    if (!matrix) return o.scene;
    if (own && !this.by) return matrix;
    return (this.by ? matrix.clone() : movement(twin.scene, matrix)).multiply(o.scene);
  }

  /** The movement of each part that it names and that is there: id -> 16 numbers, row by row. */
  moves(objects) {
    return Object.fromEntries(this.ids.filter((id) => objects.has(id)).map((id) => [id, movement(objects.get(id).scene, objects.get(id).matrix).transpose().toArray()]));
  }
}

/** What takes a part from one place to another. */
export const movement = (from, to) => to.clone().multiply(from.clone().invert());
