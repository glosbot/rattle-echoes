// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What is marked in the finished picture: selected and hovered parts, faces and edges, and regions on parts.
import * as THREE from '../vendor/three/build/three.module.js';

import { LINE_VERTEX } from './materials.js';
import { again } from './passes.js';
import { chunk } from './shaders.js';

const REGION = '#2fbf4a';

// centroid: a face seen from its edge must not be judged by a place beside it. lift: a cut face turned to the viewer
// is judged as if it lay a little nearer, as the lines around it do.
const MASK_VERTEX = `
varying vec3 vAt; centroid varying vec2 vDeep; uniform float lift, pixel;
${chunk('clipping_planes_pars_vertex', [['varying', 'centroid varying']])}
void main() { vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
#include <clipping_planes_vertex>
vAt = mvPosition.xyz; gl_Position = projectionMatrix * mvPosition;
if (isOrthographic) mvPosition.z += lift * pixel; else mvPosition.xyz *= 1.0 - lift * pixel;
vDeep = (projectionMatrix * mvPosition).zw; }`;
// The depth may differ by the slope of the face, where the picture has one on both sides too; a wall seen along
// its length gets no more than a steep one.
const MASK_FRAGMENT = `
varying vec3 vAt; centroid varying vec2 vDeep;
uniform vec2 kind; uniform sampler2D tDepth; uniform vec2 size;
float depthAt(float x, float y) { return texture2D(tDepth, (gl_FragCoord.xy + vec2(x, y)) / size).r; }
${chunk('clipping_planes_pars_fragment', [['varying', 'centroid varying']])}
void main() {
#include <clipping_planes_fragment>
vec3 s = fwidth(vAt); float slack = fwidth(gl_FragCoord.z) * min(1.0, 4.0 * max(s.x, s.y) / max(s.z, 1e-6));
float there = depthAt(0.0, 0.0);
vec2 fore = vec2(depthAt(1.0, 0.0), depthAt(0.0, 1.0)) - there, back = there - vec2(depthAt(-1.0, 0.0), depthAt(0.0, -1.0)), both = min(abs(fore), abs(back)) * step(0.0, fore * back);
float seen = step(vDeep.x / vDeep.y * 0.5 + 0.5, there + min(slack, both.x + both.y) + 1e-6); gl_FragColor = vec4(kind, kind * seen); }`;

// A selected edge, drawn over the finished picture: whole where it is seen, faint where it is hidden.
const WIRE_FRAGMENT = /* glsl */`
varying float across; uniform float width; uniform vec3 color; uniform sampler2D tDepth; uniform vec2 size;
#include <clipping_planes_pars_fragment>
void main() {
  #include <clipping_planes_fragment>
  float seen = step(gl_FragCoord.z, texture2D(tDepth, gl_FragCoord.xy / size).r + 1e-6);
  gl_FragColor = vec4(color, clamp((1.0 - abs(across)) / fwidth(across), 0.0, 1.0) * mix(0.3, 1.0, seen));
  #include <colorspace_fragment>
}`;

// A place on a part that is marked: what of it lies in a box, green, over the finished picture.
const REGION_VERTEX = `
varying vec3 vAt, vBox; uniform mat4 toBox; uniform vec3 size;
#include <clipping_planes_pars_vertex>
void main() { vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
#include <clipping_planes_vertex>
vAt = mvPosition.xyz; vBox = (toBox * vec4(position, 1.0)).xyz; gl_Position = projectionMatrix * mvPosition; }`;
const REGION_FRAGMENT = `
varying vec3 vAt, vBox; uniform vec3 size, color; uniform sampler2D tDepth; uniform vec2 extent;
#include <clipping_planes_pars_fragment>
void main() {
#include <clipping_planes_fragment>
vec3 away = abs(vBox) - size * 0.5, soft = fwidth(vBox) + 1e-6;
vec3 inside = 1.0 - smoothstep(vec2(0.0).xxx, soft, away - 0.002);
vec3 n = normalize(cross(dFdx(vAt), dFdy(vAt)));
float seen = step(gl_FragCoord.z - fwidth(gl_FragCoord.z) - 1e-6, texture2D(tDepth, gl_FragCoord.xy / extent).r);
gl_FragColor = vec4(color * (0.55 + 0.45 * abs(n.z)), 0.72 * inside.x * inside.y * inside.z * seen);
#include <colorspace_fragment>
}`;

export class Marks {
  /** @param {object} lineUniforms size of the picture and of a pixel, as the lines use them */
  constructor(renderer, lineUniforms) {
    this.renderer = renderer;
    /** Red and green: the selected, the hovered parts; blue and alpha: the same where they are not hidden. */
    this.mask = new THREE.WebGLRenderTarget(4, 4, { depthBuffer: false, samples: 4, type: THREE.HalfFloatType, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter });
    const size = this.size = { value: new THREE.Vector2() }, tDepth = this.depth = { value: null }, over = { transparent: true, depthTest: false, depthWrite: false };
    // For the parts, and for their cut faces: these lie in the section plane and are not cut by it.
    this.masks = [[1, 0], [0, 1], [1, 1], [1, 0], [0, 1], [1, 1]].map(([s, h]) => new THREE.ShaderMaterial({
      vertexShader: MASK_VERTEX, fragmentShader: MASK_FRAGMENT, clipping: true, side: THREE.DoubleSide, depthTest: false, depthWrite: false,
      blending: THREE.CustomBlending, blendEquation: THREE.MaxEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor,
      uniforms: { kind: { value: new THREE.Vector2(s, h) }, tDepth, size, lift: { value: 0 }, pixel: lineUniforms.pixel },
    }));
    // On parts, and on their cut faces.
    this.regions = [true, false].map((clipping) => new THREE.ShaderMaterial({
      ...over, vertexShader: REGION_VERTEX, fragmentShader: REGION_FRAGMENT, clipping, side: clipping ? THREE.FrontSide : THREE.DoubleSide,
      uniforms: { toBox: { value: new THREE.Matrix4() }, size: { value: new THREE.Vector3() }, color: { value: new THREE.Color(REGION) }, tDepth, extent: size },
    }));
    // Selected, and under the cursor. The stencil keeps the pieces of one line from adding up where they meet.
    this.wires = [0, 1].map(() => new THREE.ShaderMaterial({
      ...over, vertexShader: LINE_VERTEX, fragmentShader: WIRE_FRAGMENT, clipping: true, side: THREE.DoubleSide,
      stencilWrite: true, stencilRef: 1, stencilFunc: THREE.NotEqualStencilFunc, stencilZPass: THREE.ReplaceStencilOp,
      uniforms: { ...lineUniforms, width: { value: 4 }, lift: { value: 2 }, rise: { value: 1 }, color: { value: new THREE.Color() }, tDepth, size },
    }));
  }

  /** Size of the picture in pixels of the screen. */
  resize(w, h) {
    this.mask.setSize(w, h);
    this.size.value.set(w, h);
  }

  setTheme({ accent, hover }) { [accent, hover].forEach((c, i) => this.wires[i].uniforms.color.value.set(c)); }

  /** Cut what is marked at the section plane, or at nothing. */
  setPlane(plane) {
    for (const m of [...this.masks.slice(0, 3), ...this.wires, this.regions[0]]) {
      if (!!m.clippingPlanes?.length !== !!plane) m.needsUpdate = true;
      m.clippingPlanes = plane ? [plane] : [];
    }
  }

  /** Have the graphics driver make the programs of the highlight, for any part. */
  prepare(camera, { geometry, lines }) {
    // A program depends on what it draws into: the mask, or the page.
    for (const [target, mesh] of [[this.mask, new THREE.Mesh(geometry, this.masks[0])], [null, new THREE.Mesh(lines, this.wires[0])]]) {
      this.renderer.setRenderTarget(target);
      this.renderer.compile(mesh, camera);
    }
  }

  /**
   * Draw the mask of selected and hovered parts, faces and cut faces.
   * @param {{ mesh, selected: boolean, hovered: boolean, cap: boolean }[]} marks
   * @param {THREE.DepthTexture} depth of the picture
   * @param {boolean} open the cut faces are turned to the viewer
   */
  drawMask(camera, marks, depth, open) {
    const { renderer: r } = this;
    r.setClearColor(0x000000, 0);
    r.setRenderTarget(this.mask);
    r.clear();
    this.depth.value = depth;
    for (const m of this.masks.slice(3)) m.uniforms.lift.value = open ? 5 : 0;
    r.render(again(marks, ({ selected, hovered, cap }) => this.masks[(selected ? (hovered ? 2 : 0) : 1) + (cap ? 3 : 0)]), camera);
  }

  /** Draw regions and single edges over the finished picture. */
  drawOver(camera, regions, wires, depth) {
    const { renderer: r } = this;
    this.depth.value = depth;
    for (const region of regions) {
      const m = this.regions[Number(region.cap)], u = m.uniforms;
      m.side = region.cap || region.open ? THREE.DoubleSide : THREE.FrontSide; // a place on the inside is marked only where it is seen
      u.toBox.value.copy(region.toBox);
      u.size.value.copy(region.size);
      m.uniformsNeedUpdate = true;
      r.render(again([region], () => m), camera);
    }
    for (const under of [true, false]) { // a selected edge covers the mark of the cursor
      const list = wires.filter(({ hovered }) => hovered === under);
      if (!list.length) continue;
      r.clearStencil();
      r.render(again(list, () => this.wires[Number(under)]), camera);
    }
  }

  dispose() { for (const thing of [this.mask, ...this.masks, ...this.regions, ...this.wires]) thing.dispose(); }
}
