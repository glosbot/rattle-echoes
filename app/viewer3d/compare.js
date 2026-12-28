// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Two builds over each other: what only one of them has, from the depth of both.
import * as THREE from '../vendor/three/build/three.module.js';

import { materialsOf } from './facelooks.js';
import { ALL, FACES } from './passes.js';
import { pass } from './quad.js';

/**
 * How far one build may seem to lie off the other only because of the picture, in pixels of the page. A graphics card puts a corner
 * on a grid of 1/256 of a pixel, so it is up to √2/512 off, and two builds with other triangles in one face are off in
 * different ways. In a slanted face that is a distance in depth. It counts for large designs: at 4 mm a pixel it is 0.02 mm.
 */
export const SNAP = Math.SQRT2 / 256;

// What two builds have in common, from the depth of both: red where this build has something in front that the other one
// has not, green where the other one has, blue and alpha where there is a part of this, of the other build. A face is
// the same when the other one lies closer to its plane than `within` and SNAP, at this point or beside it: along an outline the
// triangles of two builds end at different points of the picture.
const CHANGE_FRAGMENT = /* glsl */`
varying vec2 vUv;
uniform sampler2D tMain, tOther;
uniform vec2 texel, range; // near, far
uniform vec2 slope;  // of the ray through the corner of the picture
uniform float pixel; // mm, at distance 1 (perspective) or anywhere (orthographic)
uniform float within; // mm
uniform float snap;   // pixels
uniform bool perspective;
float far(sampler2D map, vec2 uv) {
  float z = texture2D(map, uv).r;
  return perspective ? range.x * range.y / (range.y - z * (range.y - range.x)) : mix(range.x, range.y, z);
}
vec3 at(sampler2D map, vec2 uv) {
  float d = far(map, uv);
  vec2 p = (uv * 2.0 - 1.0) * slope;
  return perspective ? vec3(p, -1.0) * d : vec3(p, -d);
}
vec3 normalAt(sampler2D map, vec3 p) {
  vec3 l = p - at(map, vUv - vec2(texel.x, 0.0)), r = at(map, vUv + vec2(texel.x, 0.0)) - p;
  vec3 d = p - at(map, vUv - vec2(0.0, texel.y)), u = at(map, vUv + vec2(0.0, texel.y)) - p;
  return normalize(cross(abs(l.z) < abs(r.z) ? l : r, abs(d.z) < abs(u.z) ? d : u));
}
bool same(sampler2D front, sampler2D back) {
  vec3 p = at(front, vUv), n = normalAt(front, p);
  float dot1 = pixel * (perspective ? -p.z : 1.0), apart = within + snap * dot1, reach = (3.0 * dot1 + 2.0 * apart) / max(0.05, abs(dot(n, perspective ? normalize(p) : vec3(0.0, 0.0, 1.0))));
  for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) {
    vec3 gap = at(back, vUv + vec2(x, y) * texel) - p;
    if (abs(dot(gap, n)) < apart && length(gap) < reach) return true;
  }
  return false;
}
void main() {
  float a = texture2D(tMain, vUv).r, b = texture2D(tOther, vUv).r;
  gl_FragDepth = min(a, b);
  bool mine = a <= b;
  bool equal = a == b || (mine ? same(tMain, tOther) : same(tOther, tMain));
  gl_FragColor = vec4(!equal && mine, !equal && !mine, a < 1.0, b < 1.0);
}`;

export class Comparison {
  /**
   * @param {() => THREE.WebGLRenderTarget} picture makes a target like that of the picture itself, `shape` one with a depth that can be read
   * @param {{ value: number }} pixel size of a pixel, as the lines use it
   */
  constructor(renderer, quad, scene, { picture, shape, pixel }) {
    Object.assign(this, { renderer, quad, scene });
    this.other = picture();
    this.mine = shape();
    this.theirs = shape();
    this.change = shape();
    this.material = pass(CHANGE_FRAGMENT, {
      tMain: { value: this.mine.depthTexture }, tOther: { value: this.theirs.depthTexture }, texel: { value: new THREE.Vector2() }, range: { value: new THREE.Vector2() },
      slope: { value: new THREE.Vector2() }, pixel, within: { value: 0 }, snap: { value: SNAP }, perspective: { value: true },
    });
    Object.assign(this.material, { depthTest: true, depthWrite: true, depthFunc: THREE.AlwaysDepth, blending: THREE.NoBlending });
  }

  resize(w, h) {
    for (const target of [this.other, this.mine, this.theirs, this.change]) target.setSize(w, h);
    this.material.uniforms.texel.value.set(1 / w, 1 / h);
  }

  /**
   * Draw the other build into `other`, and what differs between both into `change`, whose depth is that of both.
   * @param {THREE.Object3D[]} left what is no shape: clear parts, grid, shadow
   * @param {number} within how far two faces may be apart and still count as the same, mm
   */
  draw(camera, left, within) {
    const { renderer: r, scene } = this, u = this.material.uniforms, e = camera.projectionMatrix.elements;
    camera.layers.mask = ALL[1];
    r.setRenderTarget(this.other);
    r.clear();
    r.render(scene, camera);
    this._shape(camera, 0, left, this.mine);
    this._shape(camera, 1, left, this.theirs);
    camera.layers.mask = ALL[0];
    u.range.value.set(camera.near, camera.far);
    u.slope.value.set(1 / e[0], 1 / e[5]);
    u.within.value = within;
    u.perspective.value = !!camera.isPerspectiveCamera;
    this.quad.draw(this.material, this.change);
  }

  /** The faces of a build without its lines, which lie before them. */
  _shape(camera, pass, left, target) {
    const { renderer: r, scene } = this, hidden = left.filter((o) => o.visible), behind = scene.background;
    // Faces are pushed back a little so that lines show on them, the more the steeper they are. Here their true depth counts.
    const pushed = new Set();
    scene.traverse((o) => { for (const m of materialsOf(o)) if (m.polygonOffset) pushed.add(m); });
    for (const m of pushed) m.polygonOffset = false;
    for (const o of hidden) o.visible = false;
    scene.background = null;
    camera.layers.mask = FACES[pass];
    r.setRenderTarget(target);
    r.clear();
    r.render(scene, camera);
    for (const m of pushed) m.polygonOffset = true;
    for (const o of hidden) o.visible = true;
    scene.background = behind;
  }

  dispose() {
    for (const target of [this.other, this.mine, this.theirs, this.change]) { target.dispose(); target.depthTexture.dispose(); }
    this.material.dispose();
  }
}
