// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What lies under the parts: the grid with the axes, and their soft shadow.
import * as THREE from '../vendor/three/build/three.module.js';

import { floorMaterial } from './floor.js';
import { PASSES } from './passes.js';
import { pass } from './quad.js';

const GRID_VERTEX = 'varying vec3 vWorld; void main() { vec4 w = modelMatrix * vec4(position, 1.0); vWorld = w.xyz; gl_Position = projectionMatrix * viewMatrix * w; }';
const GRID_FRAGMENT = /* glsl */`
varying vec3 vWorld;
uniform vec3 color;
uniform float alpha;
uniform float cell;
uniform vec2 centre;
uniform float reach;
float lines(vec2 p, float size, float width) {
  vec2 q = p / size, w = fwidth(q);
  vec2 g = abs(fract(q - 0.5) - 0.5) / w;
  vec2 cover = clamp(width * 0.5 + 0.5 - g, 0.0, 1.0) * (1.0 - smoothstep(0.25, 0.7, w));
  return max(cover.x, cover.y);
}
float axis(float v) { return clamp(1.3 - abs(v) / fwidth(v), 0.0, 1.0); }
void main() {
  float fade = 1.0 - smoothstep(0.25, 1.0, length(vWorld.xy - centre) / reach);
  float slant = smoothstep(0.02, 0.2, abs(normalize(cameraPosition - vWorld).z));
  float g = max(lines(vWorld.xy, cell, 1.0) * 0.4, lines(vWorld.xy, cell * 10.0, 1.2));
  vec3 c = color;
  float ax = axis(vWorld.y), ay = axis(vWorld.x);
  c = mix(c, vec3(0.75, 0.05, 0.05), ax);
  c = mix(c, vec3(0.05, 0.4, 0.06), ay * (1.0 - ax));
  gl_FragColor = vec4(c, max(g * alpha, max(ax, ay) * 0.7) * fade * slant);
}`;

const SHADOW_FRAGMENT = /* glsl */`
varying vec2 vUv;
uniform sampler2D map;
uniform float strength;
void main() { gl_FragColor = vec4(vec3(0.0), texture2D(map, vUv).r * strength); }`;

const SHADOW_BLUR_FRAGMENT = /* glsl */`
varying vec2 vUv;
uniform sampler2D map;
uniform vec2 direction;
void main() {
  float sum = 0.0, weight = 0.0;
  for (int i = -8; i <= 8; i++) {
    float w = exp(-float(i * i) / 24.0);
    sum += w * texture2D(map, vUv + direction * float(i)).r;
    weight += w;
  }
  gl_FragColor = vec4(sum / weight, 0.0, 0.0, 1.0);
}`;

// Drawn from below: the closer a part is to the ground, the darker its shadow.
const FOOTPRINT_VERTEX = `
varying float vDepth;
#include <clipping_planes_pars_vertex>
void main() { vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
#include <clipping_planes_vertex>
gl_Position = projectionMatrix * mvPosition; vDepth = gl_Position.z * 0.5 + 0.5; }`;
const FOOTPRINT_FRAGMENT = `
varying float vDepth;
#include <clipping_planes_pars_fragment>
void main() {
#include <clipping_planes_fragment>
float n = 1.0 - clamp(vDepth, 0.0, 1.0); gl_FragColor = vec4(n * n, 0.0, 0.0, 1.0); }`;

const SIZE = 512; // points of the shadow
const LONG = 1.6; // times width and height of the parts: what the floor of the realistic view reaches beyond them

export class Ground {
  /**
   * @param {THREE.Scene} scene to lie in; `parts`: the group in it whose shadow is drawn
   * @param {object} light as `floorMaterial` takes it
   */
  constructor(renderer, quad, scene, parts, light) {
    Object.assign(this, { renderer, quad, scene, parts });
    // Both lie in the opaque pass, before the parts, so that clear parts refract them.
    const under = {
      side: THREE.DoubleSide, transparent: false, depthWrite: false,
      blending: THREE.CustomBlending, blendSrc: THREE.SrcAlphaFactor, blendDst: THREE.OneMinusSrcAlphaFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor,
    };
    const options = { depthBuffer: false, type: THREE.HalfFloatType };
    this.footprint = [new THREE.WebGLRenderTarget(SIZE, SIZE, { ...options, depthBuffer: true }), new THREE.WebGLRenderTarget(SIZE, SIZE, options)];
    this.footprintMaterial = new THREE.ShaderMaterial({ vertexShader: FOOTPRINT_VERTEX, fragmentShader: FOOTPRINT_FRAGMENT, clipping: true, side: THREE.DoubleSide });
    this.footprintBlur = pass(SHADOW_BLUR_FRAGMENT, { map: { value: null }, direction: { value: new THREE.Vector2() } });
    this.below = new THREE.OrthographicCamera();
    this.shadow = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.ShaderMaterial({
      ...under, side: THREE.FrontSide,
      // The footprint is seen from below: its x runs the other way.
      vertexShader: 'varying vec2 vUv; void main() { vUv = vec2(1.0 - uv.x, uv.y); gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
      fragmentShader: SHADOW_FRAGMENT, uniforms: { map: { value: this.footprint[0].texture }, strength: { value: 0.4 } },
    }));
    this.shadow.renderOrder = -2;
    // In the realistic view: as large as the shadow of the main lamp can be, and lit as the parts are.
    this.floor = new THREE.Mesh(this.shadow.geometry, floorMaterial(under, this.footprint[0].texture, light));
    this.floor.renderOrder = -2;
    this.floor.receiveShadow = true;
    this.grid = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), new THREE.ShaderMaterial({
      ...under, vertexShader: GRID_VERTEX, fragmentShader: GRID_FRAGMENT,
      uniforms: { color: { value: new THREE.Color() }, alpha: { value: 1 }, cell: { value: 10 }, centre: { value: new THREE.Vector2() }, reach: { value: 100 } },
    }));
    this.grid.renderOrder = -1;
    this.grid.layers.enable(PASSES.indexOf('other'));
    this.shadow.visible = this.floor.visible = this.grid.visible = false;
    this.scene.add(this.shadow, this.floor, this.grid);
  }

  /** Have the graphics driver make the programs, for any shape. `target`: what the scene is drawn into. */
  prepare(camera, geometry, target) {
    const { renderer: r, scene, footprint, shadow, floor, grid } = this;
    r.setRenderTarget(footprint[0]);
    for (const material of [this.footprintMaterial, this.footprintBlur]) r.compile(new THREE.Mesh(geometry, material), camera);
    r.setRenderTarget(target);
    for (const { material, receiveShadow } of [shadow, floor, grid]) r.compile(Object.assign(new THREE.Mesh(geometry, material), { receiveShadow }), camera, scene);
  }

  /** Lay the grid and the soft shadow under the visible parts. `box` is their size, or null; `real`: for the realistic view. */
  lay(box, { grid, shadows, real }) {
    const on = !!box && !box.isEmpty();
    this.grid.visible = on && grid;
    this.shadow.visible = on && shadows && !real;
    this.floor.visible = on && shadows && real;
    if (!on) return;
    const { renderer: r, scene, parts } = this, c = box.getCenter(new THREE.Vector3()), s = box.getSize(new THREE.Vector3());
    const radius = Math.max(Math.hypot(s.x, s.y) / 2, s.z / 2, 1);
    const reach = this.reach = radius * 3.2; // how far the grid goes from the middle, mm
    const z = box.min.z - s.length() * 2e-4;
    this.grid.position.set(c.x, c.y, z);
    this.grid.scale.setScalar(reach);
    this.grid.material.uniforms.centre.value.set(c.x, c.y);
    this.grid.material.uniforms.reach.value = reach;
    if (!shadows) return;

    const half = Math.max(s.x, s.y) / 2 + radius * 0.45;
    const tall = Math.max(Math.min(s.z, radius * 0.7), radius * 0.05);
    this.shadow.position.set(c.x, c.y, z);
    this.shadow.scale.set(half * 2, half * 2, 1);
    const wide = 1 + LONG * (radius + s.z) / half;
    this.floor.position.copy(this.shadow.position);
    this.floor.scale.set(half * 2 * wide, half * 2 * wide, 1);
    this.floor.material.uniforms.wide.value = wide;
    const cam = this.below;
    Object.assign(cam, { left: -half, right: half, top: half, bottom: -half, near: 0, far: tall });
    cam.up.set(0, 1, 0);
    cam.position.set(c.x, c.y, z);
    cam.lookAt(c.x, c.y, z + 1);
    cam.updateProjectionMatrix();
    const hidden = scene.children.filter((o) => o !== parts && o.visible);
    for (const o of hidden) o.visible = false;
    const without = []; // cut faces and clear parts throw no shadow; lines, ghosts and the other build are in other layers
    parts.traverse((o) => { if ((o.userData.cap || o.userData.clear) && o.visible) { o.visible = false; without.push(o); } });
    const behind = scene.background;
    scene.background = null;
    scene.overrideMaterial = this.footprintMaterial;
    r.setClearColor(0x000000, 1);
    r.setRenderTarget(this.footprint[0]);
    r.clear();
    r.render(scene, cam);
    scene.overrideMaterial = null;
    scene.background = behind;
    for (const o of [...hidden, ...without]) o.visible = true;
    for (const step of [2.2, 1.1, 0.6]) {
      for (const [from, to, x, y] of [[0, 1, step, 0], [1, 0, 0, step]]) {
        this.footprintBlur.uniforms.map.value = this.footprint[from].texture;
        this.footprintBlur.uniforms.direction.value.set(x / SIZE, y / SIZE);
        this.quad.draw(this.footprintBlur, this.footprint[to]);
      }
    }
  }

  setTheme({ grid, gridAlpha, shadow, floor }) {
    this.grid.material.uniforms.color.value.set(grid);
    this.grid.material.uniforms.alpha.value = gridAlpha;
    this.shadow.material.uniforms.strength.value = shadow;
    this.floor.material.uniforms.strength.value = floor;
  }

  /** Cut the shadow at the section plane, or at nothing. */
  setPlane(plane) {
    const m = this.footprintMaterial;
    if (!!m.clippingPlanes?.length !== !!plane) m.needsUpdate = true;
    m.clippingPlanes = plane ? [plane] : [];
  }

  dispose() {
    for (const thing of [...this.footprint, this.footprintMaterial, this.footprintBlur]) thing.dispose();
    for (const { geometry, material } of [this.shadow, this.floor, this.grid]) { geometry.dispose(); material.dispose(); }
  }
}
