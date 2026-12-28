// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Parts that are seen through. Each shows what was drawn before it, so they are drawn after the solid parts, in layers
// from the back to the front.
import * as THREE from '../vendor/three/build/three.module.js';

import { materialsOf } from './facelooks.js';
import { fromBack } from './order.js';
import { again } from './passes.js';
import { QUAD_VERTEX } from './quad.js';

// The picture so far, with its depth, as the background of the next layer of clear parts.
const VEIL_FRAGMENT = `
varying vec2 vUv; uniform sampler2D tScene; uniform sampler2D tDepth;
void main() { gl_FragColor = texture2D(tScene, vUv); gl_FragDepth = texture2D(tDepth, vUv).r; }`;

// The way of the light through closed parts: where a ray leaves one minus where it enters it, added up over all its
// faces. What lies behind a solid part does not count: there both ends are the place of that part. Lengths are taken from
// `base` on, near the parts, because the target has only 11 bits.
const PATH_VERTEX = `
varying vec3 vAt;
#include <clipping_planes_pars_vertex>
void main() { vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
#include <clipping_planes_vertex>
vAt = mvPosition.xyz; gl_Position = projectionMatrix * mvPosition; }`;
const PATH_FRAGMENT = /* glsl */`
varying vec3 vAt; uniform sampler2D tDepth; uniform vec2 range, size; uniform float base, cap;
#include <clipping_planes_pars_fragment>
void main() {
  #include <clipping_planes_fragment>
  float z = texture2D(tDepth, gl_FragCoord.xy / size).r, slant = isOrthographic ? 1.0 : length(vAt) / -vAt.z;
  float solid = isOrthographic ? mix(range.x, range.y, z) : range.x * range.y / (range.y - z * (range.y - range.x));
  float out_ = cap != 0.0 ? cap : gl_FrontFacing ? -1.0 : 1.0;
  gl_FragColor = vec4(out_ * (min(-vAt.z, z < 1.0 ? solid : range.y) * slant - base), 0.0, 0.0, 1.0);
}`;
const LAYERS = 4; // when more cover each other, the farthest ones share a layer
const FIRST = 10; // place in the order of drawing: after everything that is solid
/** The place of what is drawn over all parts. */
export const LAST = 1e6;

export class ClearParts {
  /**
   * @param {THREE.Scene} scene `parts`: the group of all parts in it
   * @param {THREE.WebGLRenderTarget} target of the picture; `solid`: gets the depth without the clear parts, but with their cut faces
   * @param {{ value: THREE.Texture }} path gets the picture of the way through the parts, in mm
   */
  constructor(renderer, scene, parts, target, solid, path) {
    Object.assign(this, { renderer, scene, parts, target, solid, path });
    this.way = null; // the target for it, made when it is first needed
    const uniforms = { tDepth: { value: solid.depthTexture }, range: { value: new THREE.Vector2() }, size: { value: new THREE.Vector2() }, base: { value: 0 } };
    // For the parts, and for their cut faces: these lie in the section plane and are not cut by it.
    this.wayMaterials = [true, false].map((clipping) => new THREE.ShaderMaterial({
      vertexShader: PATH_VERTEX, fragmentShader: PATH_FRAGMENT, clipping, side: THREE.DoubleSide, depthTest: false, depthWrite: false,
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor, uniforms: { ...uniforms, cap: { value: 0 } },
    }));
    this.veil = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), new THREE.ShaderMaterial({
      vertexShader: QUAD_VERTEX, fragmentShader: VEIL_FRAGMENT, uniforms: { tScene: { value: target.texture }, tDepth: { value: target.depthTexture } }, depthFunc: THREE.AlwaysDepth,
    }));
    this.veil.frustumCulled = this.veil.visible = false;
    this.veil.renderOrder = -3;
    // Only for what the clear parts refract: the picture itself has it already.
    this.veil.onBeforeRender = (r, _, camera, geometry) => geometry.setDrawRange(0, r.getRenderTarget() === target ? 0 : Infinity);
    this.veil.onAfterRender = (r, _, camera, geometry) => geometry.setDrawRange(0, Infinity);
    scene.add(this.veil);
  }

  /**
   * Draw the solid parts once, and then each layer of clear parts over them.
   * @param {{ meshes: THREE.Mesh[], cap: THREE.Mesh|null, box: THREE.Box3, glass: boolean, absorbs: boolean }[]} clear glass: it bends and dyes
   *   the light; others are mixed with what is behind them
   * @param {THREE.Mesh[]} top drawn after them
   * @param {THREE.Object3D[]} under grid and shadow, already in the picture when the clear parts are drawn
   * @param {boolean} open the cut faces are turned to the viewer
   * @returns {THREE.Texture} the depth without the clear parts, but with their cut faces
   */
  draw(camera, clear, top, under, open) {
    const { renderer: r, scene, veil } = this, behind = scene.background;
    const layers = this._layers(clear, camera);
    if (!clear.some(({ glass }) => glass)) { r.render(scene, camera); return this.target.depthTexture; }
    const hide = (list) => { const was = list.filter((o) => o.visible); for (const o of was) o.visible = false; return was; };
    layers.at(-1).push(...top);
    const shown = hide(layers.flat());
    r.render(scene, camera);
    const rest = hide([...under, ...this.parts.children]), wanted = new Set(shown);
    scene.background = null;
    veil.visible = true;
    // The lines around the cut faces close the seam with the wall, where the depth can have a crack.
    const caps = [...clear.flatMap(({ cap }) => cap ?? []), ...top].filter((o) => wanted.has(o));
    for (const o of caps) o.visible = true;
    r.setRenderTarget(this.solid);
    r.clear();
    r.render(scene, camera);
    r.setRenderTarget(this.target);
    hide(caps);
    for (const layer of layers) {
      const now = layer.filter((o) => wanted.has(o));
      this._way(camera, clear.filter(({ absorbs, meshes }) => absorbs && now.includes(meshes[0])), open);
      for (const o of now) o.visible = true;
      r.render(scene, camera);
      hide(now);
    }
    veil.visible = false;
    scene.background = behind;
    for (const o of [...rest, ...shown]) o.visible = true;
    return this.solid.depthTexture;
  }

  /**
   * The parts in layers from the back to the front, and in each layer in the order in which they are drawn. A glass
   * shows what was drawn before it, so where it covers another part, or that one covers it, they are in two layers.
   */
  _layers(clear, camera) {
    const p = new THREE.Vector3();
    const parts = clear.map(({ meshes, box, glass }) => {
      const part = { meshes, glass, low: [Infinity, Infinity], high: [-Infinity, -Infinity], layer: 0 };
      for (let i = 0; i < 8; i++) {
        p.set(i & 1 ? box.max.x : box.min.x, i & 2 ? box.max.y : box.min.y, i & 4 ? box.max.z : box.min.z).applyMatrix4(camera.matrixWorldInverse);
        p.z = Math.min(p.z, -camera.near);
        p.applyMatrix4(camera.projectionMatrix);
        part.low = [Math.min(part.low[0], p.x), Math.min(part.low[1], p.y)];
        part.high = [Math.max(part.high[0], p.x), Math.max(part.high[1], p.y)];
      }
      return part;
    });
    const meet = (a, b) => [0, 1].every((k) => parts[a].low[k] < parts[b].high[k] && parts[b].low[k] < parts[a].high[k]);
    const eye = camera.isPerspectiveCamera ? { position: camera.position } : { towards: p.set(0, 0, 1).transformDirection(camera.matrixWorld) };
    const order = fromBack(clear.map(({ box }) => box), eye, meet);
    order.forEach((a, rank) => {
      const part = parts[a];
      for (const b of order.slice(0, rank)) if (meet(a, b)) part.layer = Math.max(part.layer, parts[b].layer + (part.glass || parts[b].glass ? 1 : 0));
      part.meshes.forEach((mesh, i) => { mesh.renderOrder = FIRST + rank + i / part.meshes.length; });
    });
    const layers = [], extra = Math.max(0, ...parts.map((a) => a.layer - LAYERS + 1));
    for (const a of order) (layers[Math.max(0, parts[a].layer - extra)] ??= []).push(...parts[a].meshes);
    return layers;
  }

  /** Draw the way of the light through these parts. */
  _way(camera, clear, open) {
    if (!clear.length) return;
    const { renderer: r, target: { width, height }, wayMaterials: [walls, caps] } = this, { range, size, base } = walls.uniforms, [{ clippingPlanes: planes }] = materialsOf(clear[0].meshes[0]);
    this.way ??= new THREE.WebGLRenderTarget(width, height, { type: THREE.HalfFloatType, samples: 4, depthBuffer: false });
    this.path.value = this.way.texture;
    if (!!walls.clippingPlanes?.length !== !!planes?.length) walls.needsUpdate = true;
    walls.clippingPlanes = planes;
    range.value.set(camera.near, camera.far);
    size.value.set(width, height);
    const box = clear.reduce((all, part) => all.union(part.box), new THREE.Box3()), middle = box.getCenter(new THREE.Vector3());
    base.value = camera.isPerspectiveCamera ? middle.distanceTo(camera.position) : -middle.applyMatrix4(camera.matrixWorldInverse).z;
    caps.uniforms.cap.value = open ? -1 : 1; // the light enters through a cut face that is turned to the viewer
    const list = clear.flatMap(({ meshes: [mesh], cap }) => [{ mesh, cap: false }, ...(cap ? [{ mesh: cap, cap: true }] : [])]);
    r.setClearColor(0x000000, 0);
    r.setRenderTarget(this.way);
    r.clear();
    r.render(again(list, ({ cap }) => (cap ? caps : walls)), camera);
    r.setClearColor(0x000000, 1);
    r.setRenderTarget(this.target);
  }

  resize(w, h) { this.way?.setSize(w, h); }

  dispose() {
    this.way?.dispose();
    for (const material of this.wayMaterials) material.dispose();
    this.veil.geometry.dispose();
    this.veil.material.dispose();
  }
}
