// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Changing the shaders of three.js by exchanging pieces of their text.
import * as THREE from '../vendor/three/build/three.module.js';

/**
 * @param {string} source
 * @param {[string, string][]} pairs what to look for, and what to put there
 * @returns {string} an error when a piece is not in the text: another version of three.js would silently draw something else
 */
export function put(source, pairs) {
  for (const [from, to] of pairs) {
    if (!source.includes(from)) throw new Error(`This version of three.js has no "${from}" in its shader.`);
    source = source.replace(from, () => to);
  }
  return source;
}

/** One of the pieces that three.js builds its shaders of, changed. */
export const chunk = (name, pairs) => put(THREE.ShaderChunk[name], pairs);
