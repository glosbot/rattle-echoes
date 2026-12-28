// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Ambient occlusion: how much light a point loses to the faces around it, computed from the depth of the picture.
import * as THREE from '../vendor/three/build/three.module.js';

import { pass } from './quad.js';

const AO_FRAGMENT = /* glsl */`
varying vec2 vUv;
uniform sampler2D tDepth;
uniform mat4 unproject;
uniform vec2 texel;
uniform float radius;    // mm
uniform float scale;     // pixels per mm at distance 1 (perspective) or anywhere (orthographic)
uniform bool perspective;
vec3 at(vec2 uv) {
  vec4 p = unproject * vec4(vec3(uv, texture2D(tDepth, uv).r) * 2.0 - 1.0, 1.0);
  return p.xyz / p.w;
}
void main() {
  if (texture2D(tDepth, vUv).r >= 1.0) { gl_FragColor = vec4(1.0); return; }
  vec3 p = at(vUv);
  vec3 l = p - at(vUv - vec2(texel.x, 0.0)), r = at(vUv + vec2(texel.x, 0.0)) - p;
  vec3 d = p - at(vUv - vec2(0.0, texel.y)), u = at(vUv + vec2(0.0, texel.y)) - p;
  vec3 n = normalize(cross(abs(l.z) < abs(r.z) ? l : r, abs(d.z) < abs(u.z) ? d : u));
  float reach = clamp(radius * scale / (perspective ? -p.z : 1.0), 3.0, 160.0);
  float turn = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) * 6.2831853;
  float sum = 0.0;
  const int COUNT = 18;
  for (int i = 0; i < COUNT; i++) {
    float t = (float(i) + 0.5) / float(COUNT), a = float(i) * 2.3999632 + turn;
    vec3 v = at(vUv + vec2(cos(a), sin(a)) * t * reach * texel) - p;
    float vv = dot(v, v), fall = max(0.0, 1.0 - vv / (radius * radius));
    sum += fall * max(0.0, dot(v, n) / sqrt(vv + 1e-9) - 0.12);
  }
  gl_FragColor = vec4(vec3(max(0.0, 1.0 - 2.6 * sum / float(COUNT))), 1.0);
}`;

const AO_BLUR_FRAGMENT = /* glsl */`
varying vec2 vUv;
uniform sampler2D tAO;
uniform sampler2D tDepth;
uniform vec2 direction;
uniform vec2 range; // near, far
uniform bool perspective;
float depthAt(vec2 uv) {
  float z = texture2D(tDepth, uv).r;
  return perspective ? range.x * range.y / (range.y - z * (range.y - range.x)) : mix(range.x, range.y, z);
}
void main() {
  float d = depthAt(vUv), sum = texture2D(tAO, vUv).r, weight = 1.0;
  float slope = max(abs(dFdx(d)) + abs(dFdy(d)), abs(d) * 1e-4);
  for (int i = -4; i <= 4; i++) {
    if (i == 0) continue;
    vec2 uv = vUv + direction * float(i);
    float w = exp(-float(i * i) / 9.0) * exp(-abs(depthAt(uv) - d) / (slope * (abs(float(i)) + 1.0)));
    sum += w * texture2D(tAO, uv).r;
    weight += w;
  }
  gl_FragColor = vec4(vec3(sum / weight), 1.0);
}`;

export class Occlusion {
  /** @param {THREE.DepthTexture} depth of the picture */
  constructor(quad, depth) {
    this.quad = quad;
    const target = () => new THREE.WebGLRenderTarget(4, 4, { depthBuffer: false });
    this.first = target();
    this.second = target();
    const tDepth = { value: depth }, perspective = { value: true };
    this.find = pass(AO_FRAGMENT, { tDepth, perspective, unproject: { value: new THREE.Matrix4() }, texel: { value: new THREE.Vector2() }, radius: { value: 1 }, scale: { value: 1 } });
    this.blur = pass(AO_BLUR_FRAGMENT, { tDepth, perspective, tAO: { value: null }, direction: { value: new THREE.Vector2() }, range: { value: new THREE.Vector2() } });
  }

  /** Red: the part of the light that is left. */
  get texture() { return this.first.texture; }

  /** Size of the picture in pixels of the screen. */
  resize(w, h) {
    this.first.setSize(w, h);
    this.second.setSize(w, h);
    this.find.uniforms.texel.value.set(1 / w, 1 / h);
  }

  /** @param {number} radius how far a face can take light away, mm */
  draw(camera, radius) {
    const { width, height } = this.first, a = this.find.uniforms, b = this.blur.uniforms;
    a.unproject.value.copy(camera.projectionMatrixInverse);
    a.radius.value = radius;
    a.scale.value = camera.projectionMatrix.elements[5] * height / 2;
    a.perspective.value = !!camera.isPerspectiveCamera;
    b.range.value.set(camera.near, camera.far);
    this.quad.draw(this.find, this.first);
    for (const [from, to, x, y] of [[this.first, this.second, 1, 0], [this.second, this.first, 0, 1]]) {
      b.tAO.value = from.texture;
      b.direction.value.set(x / width, y / height);
      this.quad.draw(this.blur, to);
    }
  }

  dispose() { for (const thing of [this.first, this.second, this.find, this.blur]) thing.dispose(); }
}
