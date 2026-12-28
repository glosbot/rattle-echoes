// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Materials of the parts in the display modes. Equal looks share one material, so a scene
// with hundreds of components needs only a few.
import * as THREE from '../vendor/three/build/three.module.js';

import { skin } from './skin.js';

export const DEFAULT_APPEARANCE = { color: '#b9c0c8', opacity: 1, transmission: 0, roughness: 0.55, metalness: 0 };

/** A line as a strip that is `width` pixels wide on the screen. `across` runs from -1 to 1 over it. */
export const LINE_VERTEX = /* glsl */`
attribute vec3 start;
attribute vec3 end;
attribute vec3 sideA;
attribute vec3 sideB;
uniform vec2 resolution;
uniform float width;
uniform float lift; // towards the viewer, pixels
uniform float rise; // times that for an outline
uniform float pixel; // size of one pixel at distance 1 (perspective) or anywhere (orthographic)
varying float across;
#include <clipping_planes_pars_vertex>
void main() {
  across = position.x;
  vec3 a = (modelViewMatrix * vec4(start, 1.0)).xyz, b = (modelViewMatrix * vec4(end, 1.0)).xyz;
  bool perspective = projectionMatrix[2][3] == -1.0;
  // An edge inside a curved face shows only where one side faces the viewer and the other does not.
  if (sideA != vec3(0.0)) {
    vec3 toEye = perspective ? -a : vec3(0.0, 0.0, 1.0);
    if (dot(normalMatrix * sideA, toEye) * dot(normalMatrix * sideB, toEye) > 0.0) { gl_Position = vec4(2.0, 2.0, 2.0, 1.0); return; }
  }
  if (perspective) { // cut at the near plane, or the direction on the screen is wrong
    float near = projectionMatrix[3][2] / (projectionMatrix[2][2] - 1.0);
    if (a.z > -near && b.z > -near) { gl_Position = vec4(2.0, 2.0, 2.0, 1.0); return; }
    if (a.z > -near) a = mix(b, a, (b.z + near) / (b.z - a.z));
    else if (b.z > -near) b = mix(a, b, (a.z + near) / (a.z - b.z));
  }
  // Lifted by a little more than a pixel, so the faces do not swallow the line.
  float up = (sideA != vec3(0.0) ? rise : 1.0) * lift * pixel;
  if (perspective) { a *= 1.0 - up; b *= 1.0 - up; } else { a.z += up; b.z += up; }
  vec4 mvPosition = vec4(mix(a, b, position.y), 1.0);
  #include <clipping_planes_vertex>
  vec4 A = projectionMatrix * vec4(a, 1.0), B = projectionMatrix * vec4(b, 1.0);
  vec2 along = (B.xy / B.w - A.xy / A.w) * resolution;
  along = dot(along, along) > 1e-8 ? normalize(along) : vec2(1.0, 0.0);
  vec2 offset = vec2(-along.y, along.x) * position.x + along * (position.y * 2.0 - 1.0) * 0.5;
  gl_Position = position.y < 0.5 ? A : B;
  gl_Position.xy += offset * width / resolution * gl_Position.w;
}`;

const LINE_FRAGMENT = /* glsl */`
uniform vec3 color;
uniform float opacity;
#include <clipping_planes_pars_fragment>
void main() {
  #include <clipping_planes_fragment>
  gl_FragColor = vec4(color, opacity);
}`;

const GHOST_VERTEX = /* glsl */`
varying vec3 vNormal;
varying vec3 vView;
#include <clipping_planes_pars_vertex>
void main() {
  vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
  #include <clipping_planes_vertex>
  vNormal = normalMatrix * normal;
  vView = projectionMatrix[2][3] == -1.0 ? -mvPosition.xyz : vec3(0.0, 0.0, 1.0);
  gl_Position = projectionMatrix * mvPosition;
}`;

// X-ray: thin where it is seen face on, dense at the rim.
const GHOST_FRAGMENT = /* glsl */`
uniform vec3 color;
uniform float opacity;
varying vec3 vNormal;
varying vec3 vView;
#include <clipping_planes_pars_fragment>
void main() {
  #include <clipping_planes_fragment>
  float rim = 1.0 - abs(dot(normalize(vNormal), normalize(vView)));
  gl_FragColor = vec4(color, opacity * mix(0.07, 0.62, rim * rim));
}`;

const CAP_VERTEX = `
varying vec3 vPosition;
void main() { vec4 w = modelMatrix * vec4(position, 1.0); vPosition = w.xyz; gl_Position = projectionMatrix * viewMatrix * w; }`;
const CAP_FRAGMENT = /* glsl */`
uniform vec3 color;
uniform vec3 hatch;
uniform vec3 across; // over the hatch lines, in the plane
uniform float pitch; // mm
uniform float cover;
varying vec3 vPosition;
void main() {
  float u = dot(vPosition, across) / pitch;
  float line = clamp(1.0 - abs(fract(u) - 0.5) / fwidth(u), 0.0, 1.0);
  gl_FragColor = vec4(mix(color, hatch, 0.5 * line), cover); // alpha 0: no ambient occlusion here
}`;

// The stencil is 1 where a cut face is seen. Nothing lies in front of it, so no line may show there.
const SOLID = { stencilWrite: true, stencilRef: 0, stencilZPass: THREE.ReplaceStencilOp };
// Drawn with the solid parts, so that clear parts show it.
const UNDER = {
  transparent: false, blending: THREE.CustomBlending, blendSrc: THREE.SrcAlphaFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
  blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor,
};
const NOT_ON_CUT = { stencilWrite: true, stencilRef: 1, stencilFunc: THREE.NotEqualStencilFunc };
// It changes only what is lighter than the line, so where pieces of it lie over each other it gets no darker.
const RIM = { transparent: true, blending: THREE.CustomBlending, blendEquation: THREE.MinEquation };
const FAINT = 1.8; // times as much as its faces: how clearly the edges of a ghost are seen in the realistic view
const CUT = { ...NOT_ON_CUT, stencilZPass: THREE.ReplaceStencilOp }; // where two parts overlap, the first one shows
// The highest bit of the stencil counts the faces of one part, see `Cutter.quick`. The sheet takes it away again.
const COUNT = { stencilWrite: true, stencilWriteMask: 0x80, stencilZPass: THREE.InvertStencilOp, depthTest: false, depthWrite: false, colorWrite: false, side: THREE.DoubleSide };
const SHEET = { ...CUT, stencilFuncMask: 0x80, stencilZFail: THREE.ZeroStencilOp };

export class Materials {
  constructor() {
    this.cache = new Map();
    this.planes = []; // the section plane, or none; shared by every material of the parts
    this.fresh = false; // there may be materials whose programs are not made yet
    /** Uniforms every line material shares; the stage writes them for each picture. */
    this.uniforms = { resolution: { value: new THREE.Vector2(1, 1) }, pixel: { value: 0.001 } };
    this.pitch = { value: 1 }; // of the hatch, mm
    /** The way of the light through clear parts, in mm over the picture; the stage draws it. */
    this.path = { value: null };
    /** Answers what polished metals mirror outside the realistic view; the viewer sets it. */
    this.studio = null;
    /** 1 in the pictures that a resting one of the realistic view is made of. */
    this.resting = { value: 0 };
    this.across = [{ value: new THREE.Vector3() }, { value: new THREE.Vector3() }];
  }

  _get(key, make) {
    let m = this.cache.get(key);
    if (!m) {
      m = make();
      m.clippingPlanes = this.planes;
      this.cache.set(key, m);
      this.fresh = true;
    }
    return m;
  }

  /**
   * @param {object} look appearance of the part with its own colour and opacity applied
   * @param {Part} part whose faces they are: patterns follow its axes and its size
   * @param {boolean} open the inside of the part is seen: it is a skin, or cut and not closed by a cut face. Its faces have both sides
   */
  surface(mode, look, theme, open, part) {
    const { color, opacity } = look;
    if (mode === 'xray') {
      return this._get(`xray ${color} ${opacity}`, () => new THREE.ShaderMaterial({
        vertexShader: GHOST_VERTEX, fragmentShader: GHOST_FRAGMENT, clipping: true, transparent: true, depthWrite: false, side: THREE.DoubleSide,
        uniforms: { color: { value: new THREE.Color(color) }, opacity: { value: opacity } },
      }));
    }
    const base = { ...SOLID, side: open ? THREE.DoubleSide : THREE.FrontSide, polygonOffset: !part.layered, polygonOffsetFactor: 1, polygonOffsetUnits: 1 };
    if (opacity < 1) Object.assign(base, { transparent: true, opacity, depthWrite: false });
    if (mode === 'hidden-line') return this._get(`paper ${theme.paper} ${opacity} ${open} ${!!part.layered}`, () => new THREE.MeshBasicMaterial({ ...base, color: theme.paper }));
    // Bodies differ in their patterns and absorption only by their box. Through an open one no way of the light is known.
    const box = look.layers || look.pattern || look.absorption ? part.box : null, { lacks, ...drawn } = look;
    if (open) drawn.absorption = null;
    const real = mode === 'real';
    if (real) Object.assign(base, { clipShadows: true, shadowSide: open ? THREE.DoubleSide : THREE.BackSide });
    return this._get(`skin ${JSON.stringify([drawn, box, open, !!part.layered])} ${real}`, () => skin(base, drawn, box, this.path, real ? null : this.studio(), real ? this.resting : null));
  }

  /**
   * @param {'edge'|'faint'|'rim'|'line'|'hidden'|'back'|'cut'} kind edge: on shaded parts; rim: on what one sees sharply through in
   *   the realistic view; faint: on the ghosts of that view; line: the drawing itself; hidden: lines behind faces; back: lines seen through a clear part; cut: outline of the cut faces
   * @param {boolean} late drawn after the clear parts
   * @param {boolean} clear of a clear part. Its outline follows the facets in a zigzag, partly behind them, and is
   *   lifted more; on a solid part that would show outlines that are behind it
   * @param {string|null} own the colour, when it is not that of the theme
   */
  lines(kind, theme, opacity, late = false, clear = false, own = null) {
    const color = own ?? (kind === 'rim' ? theme.rim : ['edge', 'back', 'faint'].includes(kind) ? theme.edge : theme.line);
    const alpha = kind === 'hidden' ? 0.16 : kind === 'back' ? 0.5 : opacity < 1 ? Math.max(0.15, opacity) : 1;
    const strong = kind === 'faint' && !late ? FAINT : 1; // the picture of the ghosts is mixed in by its alpha, so there a line can count more than the faces
    const m = this._get(`${kind} ${color} ${alpha} ${late} ${clear}`, () => new THREE.ShaderMaterial({
      ...(kind === 'cut' ? {} : NOT_ON_CUT), vertexShader: LINE_VERTEX, fragmentShader: LINE_FRAGMENT, clipping: true, side: THREE.DoubleSide,
      ...(kind === 'back' ? UNDER : kind === 'rim' ? RIM : { transparent: alpha < 1 || late }), depthWrite: alpha === 1 && kind !== 'rim', depthFunc: kind === 'hidden' ? THREE.GreaterDepth : THREE.LessEqualDepth,
      uniforms: {
        ...this.uniforms, width: { value: { edge: 1.1, faint: 1.1, rim: 1.1, line: 1.4, hidden: 1, back: 1, cut: 1.6 }[kind] }, lift: { value: 1.6 }, rise: { value: clear ? 3 : 1 },
        color: { value: new THREE.Color(color).multiplyScalar(strong) }, opacity: { value: kind === 'faint' ? strong : alpha },
      },
    }));
    if (kind === 'cut') m.clippingPlanes = null; // it lies in the plane
    return m;
  }

  /** The cut face of a part, or of a ghost. `lean` (0 or 1) is the direction of the hatch, so that neighbours differ. `quick`: painted where `count` found it. */
  cap(mode, look, theme, lean, ghost, quick = false) {
    const paper = mode === 'hidden-line', color = paper ? theme.paper : look.color, calm = mode === 'real' ? 0.35 : 1; // how strong the hatch is
    const m = this._get(`cap ${color} ${paper} ${lean} ${ghost} ${calm} ${quick}`, () => {
      const c = new THREE.Color(color), dark = c.r + c.g + c.b < 0.5;
      return new THREE.ShaderMaterial({
        ...(quick ? SHEET : CUT), vertexShader: CAP_VERTEX, fragmentShader: CAP_FRAGMENT, side: THREE.DoubleSide,
        uniforms: {
          color: { value: c.clone().multiplyScalar(paper ? 1 : 0.92) },
          hatch: { value: paper ? new THREE.Color(theme.line) : dark ? c.clone().addScalar(0.3 * calm ** 2) : c.clone().multiplyScalar(1 - 0.75 * calm) },
          across: this.across[lean], pitch: this.pitch, cover: { value: ghost ? 1 : 0 },
        },
      });
    });
    m.clippingPlanes = null; // it lies in the plane
    return m;
  }

  /** Draws nothing, but counts the faces of a part. */
  count() { return this._get('count', () => new THREE.MeshBasicMaterial(COUNT)); }

  /** Clip every material at `plane`, or at nothing. */
  setPlane(plane) {
    const change = !!plane !== this.planes.length > 0;
    this.planes = plane ? [plane] : [];
    this.fresh ||= change;
    if (plane) {
      const n = plane.normal, u = n.x ? new THREE.Vector3(0, 1, 0) : new THREE.Vector3(1, 0, 0), v = new THREE.Vector3().crossVectors(n, u);
      this.across[0].value.copy(u).add(v).normalize();
      this.across[1].value.copy(u).sub(v).normalize();
    }
    for (const m of this.cache.values()) {
      if (!m.clippingPlanes) continue;
      m.clippingPlanes = this.planes;
      if (change) m.needsUpdate = true;
    }
  }

  /** Free the materials that are not in the set `used`. */
  sweep(used) {
    for (const [key, m] of this.cache) if (!used.has(m)) { m.dispose(); this.cache.delete(key); }
  }

  dispose() { this.sweep(new Set()); }
}
