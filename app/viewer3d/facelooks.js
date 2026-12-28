// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Faces with a look of their own. The triangles of a part are sorted by it, so that each look is one stretch of them.

/** The names of the looks that single faces of a mesh have, each once. `model`: what the scene says about them, or null. */
export const looksOf = (model) => [...new Set(model?.faces.flatMap(({ look }) => look ?? []))];

/**
 * @param {Uint32Array} corner three places per triangle in the list of the vertices
 * @param {ArrayLike<number>} faces number of the face at each vertex
 * @param {object} model names the look of a face, when it has one of its own
 * @returns {{ corner: Uint32Array, starts: number[] }} the same triangles: first those that look as the part, then those
 *   of each look in the order of `looksOf`; and where each of these stretches starts in the new list, with its end
 */
export function byLook(corner, faces, model) {
  const names = [undefined, ...looksOf(model)], stretches = names.map(() => []);
  for (let i = 0; i < corner.length; i += 3) stretches[names.indexOf(model.faces[faces[corner[i]]].look)].push(corner[i], corner[i + 1], corner[i + 2]);
  const starts = [0];
  for (const { length } of stretches) starts.push(starts.at(-1) + length);
  return { corner: Uint32Array.from(stretches.flat()), starts };
}

/** The materials that a mesh is drawn with: one, or one per look; of an object that is no mesh none. */
export const materialsOf = ({ material }) => (material ? [material].flat() : []);
