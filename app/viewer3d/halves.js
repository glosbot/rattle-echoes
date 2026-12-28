// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Pictures whose pixels are numbers for light, not bytes. They are kept in halves of 16 bits: every graphics card mixes
// neighbouring pixels of these, and not every iPhone does it with 32 bits, where such a picture would be black.
import * as THREE from '../vendor/three/build/three.module.js';

/** The numbers as the picture keeps them; 1 part in 1000 is what they know. */
export function halves(numbers) {
  const { toHalfFloat } = THREE.DataUtils, made = new Uint16Array(numbers.length);
  for (let i = 0; i < made.length; i++) made[i] = toHalfFloat(numbers[i]);
  return made;
}

/** @param {ArrayLike<number>} numbers red, green, blue and alpha of each pixel, row by row; as `halves` when they are 16 bits */
export function lightPicture(numbers, wide, high) {
  const picture = new THREE.DataTexture(numbers instanceof Uint16Array ? numbers : halves(numbers), wide, high, THREE.RGBAFormat, THREE.HalfFloatType);
  picture.minFilter = picture.magFilter = THREE.LinearFilter;
  picture.needsUpdate = true;
  return picture;
}

/**
 * The numbers of a picture of all that is around, `wide` pixels around the horizon, as three.js reads such a one: Y up.
 * @param {(x: number, y: number, z: number, out: number[]) => ArrayLike<number>} light red, green and blue from a direction; it may write them into `out`
 */
export function allAround(wide, light) {
  const high = wide / 2, numbers = new Float32Array(wide * high * 4), out = [0, 0, 0];
  const turns = Array.from({ length: wide }, (_, i) => ((i + 0.5) / wide - 0.5) * 2 * Math.PI), cos = turns.map(Math.cos), sin = turns.map(Math.sin);
  for (let row = 0, at = 0; row < high; row++) {
    const up = ((row + 0.5) / high - 0.5) * Math.PI, level = Math.cos(up), y = Math.sin(up);
    for (let column = 0; column < wide; column++, at += 4) {
      const c = light(level * cos[column], y, level * sin[column], out);
      numbers[at] = c[0]; numbers[at + 1] = c[1]; numbers[at + 2] = c[2]; numbers[at + 3] = 1;
    }
  }
  return halves(numbers);
}
