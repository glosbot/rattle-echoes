// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What is behind the parts: a colour above and one below, and in a dark theme a soft light behind the middle. Black parts are
// as bright as a dark ground, so only a light behind them shows where they end. Grey ones are as bright as that light and are
// seen better without it, so it is as strong as the parts need that are there.
import * as THREE from '../vendor/three/build/three.module.js';
import { halves, lightPicture } from './halves.js';

const SIZE = 32; // points of the picture in each direction; the graphics card fills in between
const WIDE = 0.5, HIGH = 0.45; // of the picture: how far from its middle the light behind has lost two thirds
const UP = 0.5; // where its middle is, from below

// How much light the colour of a part gives back, 1 is white: below BLACK it needs the light behind it, up to GREY the dark ground.
export const BLACK = 0.045;
const GREY = 0.28;
const FEW = 0.1;    // of all parts: black ones that count less than this hardly change the light
const ENOUGH = 1.5; // times the share of the black parts: from two thirds on the light is as strong as it gets
const SLOW = 90; // ms in which the light comes two thirds nearer to what it should be
const THERE = 0.004; // less than one step of brightness is left

/**
 * How strong the light behind the parts should be, 0 to 1. A part counts by the square of its area: the large ones make the
 * outline, and many small ones are mostly inside.
 * @param {{ bright: number, area: number }[]} parts how much light the colour of each gives back, and how large it is, in any unit
 */
export function lightBehind(parts) {
  const sum = (from, to) => parts.reduce((all, { bright, area }) => all + (bright >= from && bright < to ? area ** 2 : 0), 0), black = sum(0, BLACK);
  return black && Math.min(1, ENOUGH * black / (black + sum(BLACK, GREY) + FEW * sum(0, Infinity)));
}

/** The tone curve of the last pass, backwards, so the background arrives as chosen. */
function untone({ r, g, b }) {
  const q = Math.min(Math.max(r, g, b), 0.985);
  if (q < 0.76) return [r, g, b];
  const p = 0.0576 / (1 - q) + 0.52, white = 1 - 1 / (0.15 * (p - q) + 1);
  return [r, g, b].map((v) => (v - q * white) * p / (q * (1 - white)));
}

export class Backdrop {
  constructor() {
    this.texture = lightPicture(new Float32Array(4 * SIZE * SIZE), SIZE, SIZE);
    this.light = this.aim = null; // how strong the light behind is, and is to become, 0 to 1; null: nobody has said yet
  }

  /** @param {(string|THREE.Color|null)[]} colours above, below, and that of the light behind the middle, or null for none */
  set(colours) {
    this.colours = colours;
    this.light = this.aim;
    this._draw();
  }

  /** How bright it is behind the middle, 0 to 1; 0 also where the theme has no light there. */
  get glow() { return this.colours[2] ? this.light : 0; }

  /** Let the light behind become so strong, 0 to 1. `soon`: at once, as also the first time. */
  become(light, soon) {
    this.aim = light;
    if (!soon && this.light !== null) return;
    if (this.light !== light) { this.light = light; this._draw(); }
  }

  /** One frame of its change. Returns whether the picture has to be drawn again. `ms`: since the last frame. */
  step(ms) {
    if (this.light === this.aim) return false;
    if (!this.colours[2]) { this.light = this.aim; return false; }
    this.light = this.aim + (this.light - this.aim) * Math.exp(-ms / SLOW);
    if (Math.abs(this.light - this.aim) < THERE) this.light = this.aim;
    this._draw();
    return true;
  }

  _draw() {
    const [above, below, glow] = this.colours, [top, bottom, light] = [above, below, glow ?? above].map((c) => new THREE.Color(c)), c = new THREE.Color(), { data } = this.texture.image, part = (i) => i / (SIZE - 1);
    for (let y = 0; y < SIZE; y++) for (let x = 0; x < SIZE; x++) {
      c.lerpColors(bottom, top, part(y));
      if (glow) c.lerp(light, this.light * Math.exp(-(((part(x) - 0.5) / WIDE) ** 2) - ((part(y) - UP) / HIGH) ** 2));
      data.set(halves([...untone(c), 1]), (y * SIZE + x) * 4);
    }
    this.texture.needsUpdate = true;
  }

  dispose() { this.texture.dispose(); }
}
