// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The picture of the realistic view while nothing moves: the mean of many, each lit from two other points of the room and
// moved by a part of a pixel. It starts from the picture that was shown while something moved and gets better with each.
import * as THREE from '../vendor/three/build/three.module.js';

import { pass } from './quad.js';

/** Pictures that one at rest is made of. */
export const COUNT = 96;
// The moving picture counts as much as HEAD at the start, or the first shadows, hard and few, would flicker. Each picture
// counts one more than that before it, the first one EARLY, so at the end 1 % of the moving one with its other shadow is left.
const HEAD = 50, EARLY = 5;

const SEED = /* glsl */`
varying vec2 vUv;
uniform sampler2D tScene, tAO;
void main() {
  vec4 c = texture2D(tScene, vUv);
  gl_FragColor = vec4(c.rgb * mix(1.0, texture2D(tAO, vUv).r, c.a), 0.0);
}`;
/**
 * The picture that was just drawn, with worn edges. A drawing has edges without any width; those of a made part are a little
 * round, mirror a lamp somewhere and are seen by that, also where the faces beside them are equally bright. The depth says
 * where they are: along a flat face it changes evenly from pixel to pixel, whatever its slope.
 */
const WORN = /* glsl */`
#define LIFT 0.32   // times brighter an edge is
#define SHINE 0.035 // and by this, which a dark part needs; 1 is a white sheet
#define HOLLOW 0.2  // darker where two faces meet in a hollow
varying vec2 vUv;
uniform sampler2D tScene, tDepth;
uniform vec2 texel;           // from here to the pixels that are compared
uniform float near, far, tall; // tall: pixels of a length at its own distance, in perspective; in the other projection pixels of a mm
uniform bool perspective;
uniform float crisp; // how much of all this
/** How far the face bends back on both sides of this pixel, about as an angle: above 0 an edge, below 0 a hollow. */
float bend(float here, vec2 to, float scale) {
  float a = (texture2D(tDepth, vUv - to).r - here) * scale, b = (texture2D(tDepth, vUv + to).r - here) * scale, slope = min(abs(a), abs(b));
  return (a + b) / 2.0 / (1.0 + slope * slope) * (1.0 - 0.5 * smoothstep(12.0, 24.0, max(abs(a), abs(b)))); // half of it before something far behind, or every outline would shine
}
void main() {
  vec4 c = texture2D(tScene, vUv);
  float here = texture2D(tDepth, vUv).r;
  if (here < 1.0) {
    float scale = (far - near) * tall * (perspective ? 1.0 / (far - here * (far - near)) : 1.0);
    float x = bend(here, vec2(texel.x, 0.0), scale), y = bend(here, vec2(0.0, texel.y), scale);
    float edge = smoothstep(0.12, 0.45, max(x, y)), hollow = smoothstep(0.12, 0.45, -min(x, y)) * (1.0 - edge);
    c.rgb = c.rgb * (1.0 + LIFT * crisp * edge - HOLLOW * hollow) + SHINE * crisp * edge;
  }
  gl_FragColor = c;
}`;

/** The i-th of evenly spread points in a square: any number of the first ones fills it evenly. */
export const spread = (i) => [(0.5 + i * 0.7548776662466927) % 1, (0.5 + i * 0.5698402909980532) % 1];

export class Rest {
  /**
   * @param {THREE.Texture} picture that the parts are drawn into; alpha is how much of it the occlusion darkens
   * @param {THREE.Texture} depth of it
   * @param {THREE.Texture} occlusion of the moving picture
   */
  constructor(quad, picture, depth, occlusion) {
    this.quad = quad;
    this.target = new THREE.WebGLRenderTarget(4, 4, { depthBuffer: false, type: THREE.HalfFloatType });
    this.seed = pass(SEED, { tScene: { value: picture }, tAO: { value: occlusion } });
    this.copy = pass(WORN, { tScene: { value: picture }, tDepth: { value: depth }, texel: { value: new THREE.Vector2() }, near: { value: 1 }, far: { value: 2 }, tall: { value: 1 }, perspective: { value: true }, crisp: { value: 1 } });
    Object.assign(this.copy, { transparent: true, blending: THREE.CustomBlending, blendSrc: THREE.ConstantAlphaFactor, blendDst: THREE.OneMinusConstantAlphaFactor });
    this.count = 0;
  }

  get texture() { return this.target.texture; }

  /** Something changed: begin again. */
  drop() { this.count = 0; }

  /** Take the picture that shows the parts moving as the first one. */
  begin() {
    this.sum = HEAD;
    this.quad.draw(this.seed, this.target);
  }

  /** Mix in the picture that was just drawn. `ratio`: its pixels for one of the page. */
  add(camera, ratio) {
    const { uniforms: f } = this.copy, { width, height } = this.target, step = Math.max(1, Math.round(ratio));
    this.count++;
    f.texel.value.set(step / width, step / height);
    f.perspective.value = !!camera.isPerspectiveCamera;
    [f.near.value, f.far.value, f.tall.value] = [camera.near, camera.far, camera.projectionMatrix.elements[5] * height / 2 / step];
    const weight = EARLY + this.count - 1;
    this.sum += weight;
    this.copy.blendAlpha = weight / this.sum;
    this.quad.draw(this.copy, this.target);
  }

  resize(w, h) { this.target.setSize(w, h); this.drop(); }

  dispose() { for (const thing of [this.target, this.seed, this.copy]) thing.dispose(); }
}
