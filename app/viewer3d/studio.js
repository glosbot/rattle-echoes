// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The surroundings that polished metals mirror. Such a metal looks like what stands around it and like little else. So
// it is black in no direction here, and even in none, or a flat face would show plain grey.
import * as THREE from '../vendor/three/build/three.module.js';
import { allAround, lightPicture } from './halves.js';

const SIZE = 512; // pixels around the horizon; everything here is wider than the few degrees that one of them is
const smooth = (from, to, v) => { const t = Math.min(1, Math.max(0, (v - from) / (to - from))); return t * t * (3 - 2 * t); };

/**
 * How bright it is in a direction, 1 being a white sheet. Four lamps stand around the part and lean, so that they cross
 * a face at a slant. Seen from the four sides and the four corners, level or from 35 degrees above or below, a flat face
 * mirrors the edge of a lamp: there the light changes most.
 * @param {number} x of a direction of length 1, Z up
 */
export function brightness(x, y, z) {
  const up = Math.asin(Math.min(1, Math.max(-1, z))), around = Math.atan2(y, x), pole = smooth(0.8, 0.95, Math.abs(z));
  const lamp = smooth(-0.8, 0.8, Math.sin(4 * around + up * 180 / 35)) * (1 + 0.3 * Math.cos(around - 1)), over = smooth(-0.35, 0.35, 0.7 * x + 0.7 * y);
  return 0.4 + 0.05 * smooth(-0.2, 0.2, z) + (0.7 + 0.2 * smooth(-0.2, 0.2, z)) * (lamp + (over - lamp) * pole);
}

let known = null; // another viewer does not work it out again
/** The surroundings from all sides, as `lightPicture` takes them. */
export const studioNumbers = () => (known ??= allAround(SIZE, (x, y, z, out) => out.fill(brightness(x, y, z))));

/** The surroundings as the renderer takes them, blurred for every roughness. The caller disposes of the target. */
export function studio(renderer) {
  const picture = lightPicture(studioNumbers(), SIZE, SIZE / 2), made = new THREE.PMREMGenerator(renderer);
  picture.mapping = THREE.EquirectangularReflectionMapping;
  const target = made.fromEquirectangular(picture);
  picture.dispose();
  made.dispose();
  return target;
}
