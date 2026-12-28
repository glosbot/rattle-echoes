// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The room of the realistic view, computed from a few numbers: a large soft lamp above the parts in front on the left,
// a tall one behind them on the right, four soft panels around the walls, a ceiling, and a floor that mirrors the panels.
// Polished metal looks like what stands around it: with even walls it would be plain grey. The parts stand still in it, so their light does not change when they are looked at from elsewhere.
import * as THREE from '../vendor/three/build/three.module.js';

const V3 = THREE.Vector3;
export const smooth = (from, to, v) => { const t = Math.min(1, Math.max(0, (v - from) / (to - from))); return t * t * (3 - 2 * t); };
export const mix = (a, b, t) => a + (b - a) * t;

/** A lamp with four straight sides: where it is, half its width and height as seen from the parts (tangents), how bright. 1 is a white sheet. */
export const lamp = (towards, wide, high, bright, colour) => {
  const z = new V3(...towards).normalize(), x = new V3(0, 0, 1).cross(z).normalize();
  return { z, x, y: new V3().crossVectors(z, x), wide, high, bright, colour };
};
const MAIN = lamp([-0.65, -0.68, 0.95], 0.32, 0.32, 6.04, [1, 0.985, 0.955]);
const BEHIND = lamp([0.55, 0.9, 0.42], 0.16, 0.7, 2.4, [0.95, 0.98, 1]);
const SOFT = 0.12; // of its size: how far the edge of a lamp is blurred

/** The share of a lamp that is seen in the direction d, 0 to 1. */
function seen({ z, x, y, wide, high }, d) {
  const deep = d.dot(z);
  if (deep <= 0) return 0;
  const edge = (v, half) => 1 - smooth(1 - SOFT, 1 + SOFT, Math.abs(v / deep) / half);
  return edge(d.dot(x), wide) * edge(d.dot(y), high);
}

/**
 * Walls with the panels, ceiling, floor and the lamp behind: all light but that of the main lamp. Red, green and blue; 1 is
 * a white sheet. The panels lean, so that they cross a flat face at a slant: seen from the four sides and the four corners,
 * level or from 35 degrees above or below, it mirrors the edge of one, where the light changes most. Written into `out`.
 */
function around(d, out = [0, 0, 0]) {
  const up = Math.asin(Math.min(1, Math.max(-1, d.z))) * 180 / Math.PI, back = seen(BEHIND, d) * BEHIND.bright;
  const panel = smooth(-0.35, 1, Math.sin(4 * Math.atan2(d.y, d.x) + up / 35 * Math.PI));
  const wall = mix(mix(0.1, 0.68, panel), mix(0.13, 1.02, panel), smooth(-15, 10, up)), pole = up < 0 ? 0.32 : 0.62;
  const light = mix(wall, pole, smooth(48, 75, Math.abs(up)));
  out[0] = light + back * BEHIND.colour[0]; out[1] = light + back * BEHIND.colour[1]; out[2] = light * 1.01 + back * BEHIND.colour[2];
  return out;
}

const ROWS = 48, COLUMNS = 96; // directions that the sums below are taken over
/** Directions over the whole sphere, each with the solid angle around it. */
const CELLS = Array.from({ length: ROWS * COLUMNS }, (_, i) => {
  const step = Math.PI / ROWS, up = (Math.floor(i / COLUMNS) + 0.5) * step - Math.PI / 2, turn = (i % COLUMNS + 0.5) * 2 * Math.PI / COLUMNS;
  return { d: new V3(Math.cos(up) * Math.cos(turn), Math.cos(up) * Math.sin(turn), Math.sin(up)), size: Math.cos(up) * step * 2 * Math.PI / COLUMNS };
});
const add = (sum, v, by) => { for (let k = 0; k < 3; k++) sum[k] += v[k] * by; };
const grey = ([r, g, b]) => (r + g + b) / 3;

/**
 * What the parts are lit by and what they mirror, from the numbers of a place.
 * @param {object} main the lamp that throws the sharp shadow, as `lamp` makes it
 * @param {(d: THREE.Vector3, out?: number[]) => number[]} around all other light that comes from the direction d; it may write it into `out`
 * @param {number[]} power all light of the main lamp, over pi, as if it came from one direction; without it the sum over the lamp
 */
export function surroundings(main, around, power = null) {
  /** Everything that the parts are lit by and that they mirror. Written into `out`: a picture asks for half a million directions. */
  const brightness = (d, out = [0, 0, 0]) => {
    const share = seen(main, d) * main.bright, other = around(d, out);
    for (let k = 0; k < 3; k++) out[k] = other[k] + share * main.colour[k];
    return out;
  };
  if (!power) {
    power = [0, 0, 0];
    for (const { d, size } of CELLS) add(power, main.colour, seen(main, d) * main.bright * size / Math.PI);
  }
  // All other light, in steps that can be looked up: a direction is found as often as light comes from there.
  let sum = 0;
  const rest = CELLS.map(({ d, size }) => { const colour = around(d), light = grey(colour); sum += light * size / Math.PI; return { d, tint: colour.map((v) => v / light), upTo: sum }; });
  return {
    around, brightness,
    /** All other light on a face that looks towards n, over pi. */
    others(n) {
      const sum = [0, 0, 0];
      for (const { d, size } of CELLS) { const part = d.dot(n); if (part > 0) add(sum, around(d), part * size / Math.PI); }
      return sum;
    },
    /** The light on a face that looks towards n, over pi: how bright white paper is there. */
    onFace(n) {
      const sum = [0, 0, 0];
      for (const { d, size } of CELLS) { const part = d.dot(n); if (part > 0) add(sum, brightness(d), part * size / Math.PI); }
      return sum;
    },
    MAIN_LIGHT: { towards: main.z, colour: power },
    /** A point of the main lamp; a and b from 0 to 1 are the place on it. All its points together give `MAIN_LIGHT`. */
    onLamp: (a, b) => main.z.clone().addScaledVector(main.x, (2 * a - 1) * main.wide).addScaledVector(main.y, (2 * b - 1) * main.high).normalize(),
    /** One of the directions from which the other light comes, and all of that light, over pi, as if it came from there. a and b from 0 to 1. */
    fromAround(a, b) {
      // First the row, then the place in it, so that evenly spread numbers give evenly spread directions.
      const end = (row) => rest[(row + 1) * COLUMNS - 1].upTo, find = (n, is) => { let low = 0; while (low < n - 1 && !is(low)) low++; return low; };
      const row = find(ROWS, (r) => end(r) > a * sum), from = row ? end(row - 1) : 0;
      const { d, tint } = rest[row * COLUMNS + find(COLUMNS, (c) => rest[row * COLUMNS + c].upTo > from + b * (end(row) - from))];
      return { towards: d, colour: tint.map((v) => v * sum) };
    },
    /** The other light in the form in which three.js lights with it from all sides at once, without shadows. */
    aroundProbe() {
      const probe = new THREE.LightProbe(), basis = [];
      for (const { d, size } of CELLS) {
        THREE.SphericalHarmonics3.getBasisAt(d, basis);
        const light = new V3(...around(d)).multiplyScalar(size);
        probe.sh.coefficients.forEach((c, i) => c.addScaledVector(light, basis[i]));
      }
      return probe;
    },
  };
}

/** The room itself. */
export const ROOM = surroundings(MAIN, around);
export const { MAIN_LIGHT, onLamp, fromAround, aroundProbe, brightness, onFace } = ROOM;
