// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Printed layers, wood grain, plywood, cloth, brushed metal and circuit board, computed in the material without any picture.
//
// Every point is judged by its place in the body, in mm along the body's own axes, so a pattern goes through the body
// and does not swim when it moves. Each pattern changes the colour by a factor whose mean is 1 and fades out where it
// is finer than the pixels: from afar the look has its plain colour and nothing flickers.
import * as THREE from '../vendor/three/build/three.module.js';

import { EVEN } from './looks.js';
import { chunk, put } from './shaders.js';

const VERTEX = /* glsl */`
varying vec3 vBody;
varying vec3 vBodyNormal;
void main() {
  vBody = position;
  vBodyNormal = normal;`;

const DECLARED = /* glsl */`
varying vec3 vBody;
varying vec3 vBodyNormal;
uniform mat3 normalMatrix;
#ifdef LAYERS
uniform vec3 rise;        // the direction of building
uniform vec2 layer;       // height in mm, strength
#endif
#ifdef PATTERN
uniform mat3 frame;       // columns: along the pattern, and the two axes across it
uniform vec3 middle;      // where the pattern starts, mm
uniform float scale;      // mm
uniform float strength;   // how clearly the pattern is seen, 0 to 1
uniform vec3 dark;        // colour of every second ply
uniform float outer;      // number of the outermost ply, counted from the one in the middle, which is 0
#endif
#ifdef USE_ANISOTROPY
vec3 groove = vec3(0.0);  // along the grooves of the surface, in the axes of the body; shorter where they leave the face
#endif

// How much a value changes from pixel to pixel. Not fwidth: that adds the two directions of the screen, so a pattern would
// fade sooner on a wall that stands aslant than on a round corner beside it.
float change(float v) { return length(vec2(dFdx(v), dFdy(v))); }
vec2 change(vec2 v) { return vec2(change(v.x), change(v.y)); }
vec3 change(vec3 v) { return vec3(change(v.x), change(v.y), change(v.z)); }
float hash(vec3 p) { p = fract(p * vec3(0.1031, 0.1030, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.x + p.y) * p.z); }
/** Smooth noise with one value per unit, 0 to 1. */
float noise(vec3 p) {
  vec3 i = floor(p), f = p - i;
  f *= f * (3.0 - 2.0 * f);
  return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
    mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + 1.0), f.x), f.y), f.z);
}
/** The same around 0, and nothing of it where the pixels are too large for it. */
float fine(vec3 p) { vec3 w = change(p); return (noise(p) - 0.5) * (1.0 - smoothstep(0.3, 0.8, max(w.x, max(w.y, w.z)))); }
`;

// In: n, the normal in the axes of the body. Out: tint, a factor for the colour; slope, the rise of the surface per mm;
// roughnessFactor and groove.
const LAYERS = /* glsl */`
#ifdef LAYERS
{
  float t = dot(vBody, rise) / layer.x, f = fract(t) * 2.0 - 1.0, w = change(t);
  float wall = length(rise - n * dot(n, rise)), far = smoothstep(0.12, 0.4, w), seen = layer.y * wall * (1.0 - far); // none on top and bottom
  slope -= rise * f * abs(f) * seen; // each layer is a round bead
  float seam = f * f * f * f;
  tint *= 1.0 + seen * (0.5 * (0.2 - seam * seam * 1.8) + 0.12 * (hash(vec3(floor(t), 7.0, 3.0)) - 0.5));
  roughnessFactor = min(1.0, roughnessFactor + 0.12 * layer.y * wall * far); // too fine to be seen: a duller wall
  #ifdef USE_ANISOTROPY
  groove = cross(n, rise);
  #endif
}
#endif
`;

const PATTERN = /* glsl */`
#ifdef PATTERN
{
  vec3 q = (vBody - middle) * frame, m = n * frame; // place and normal: along, across, across
  float lies = length(vec2(m.y, m.z)); // how much of the direction lies in the face
  vec3 paint = vec3(1.0), raised = vec3(0.0); // tint and slope of the pattern alone
  float plain = roughnessFactor;
#if PATTERN == GRAIN
  // Rings around the heart of a tree that lies below the body. The trunk is bent, and thinner at one end: so the rings
  // run out in long arcs on the faces along it.
  float bend = noise(vec3(q.x / (scale * 22.0), q.yz / (scale * 7.0))) * 2.4 + noise(vec3(q.x / (scale * 6.0), q.yz / (scale * 2.5))) * 0.35;
  float ring = length(q.yz) / scale + q.x / (scale * 15.0) + bend, f = fract(ring);
  vec3 dot3 = change(q) / scale;
  float w = max(change(ring), 0.25 * max(dot3.x, max(dot3.y, dot3.z))); // over the heart the rings are wide, but not without limit
  float late = f * f * f * (1.0 - smoothstep(0.93, 1.0, f)); // slowly darker over the year, then at once light again
  float rings = (0.218 - late) * (0.75 + 0.5 * hash(vec3(floor(ring), 1.0, 5.0))) * (1.0 - smoothstep(0.2, 0.5, w));
  float fibres = fine(vec3(q.x / (scale * 3.0), q.yz / (scale * 0.09))) * 0.24 + fine(vec3(q.x / (scale * 9.0), q.yz / (scale * 0.4))) * 0.16 * lies;
  paint = pow(vec3(max(0.0, 1.0 + rings * 0.55 + fibres)), vec3(0.85, 1.0, 1.25)); // dark wood is redder
  roughnessFactor = clamp(roughnessFactor - fibres * 0.4, 0.05, 1.0);
#elif PATTERN == BRUSHED
  // Long scratches of three widths. A face across them shows none.
  float strokes = fine(vec3(q.x / (scale * 60.0), q.yz / scale)) + 0.8 * fine(vec3(q.x / (scale * 35.0), q.yz / (scale * 0.37))) + 0.6 * fine(vec3(q.x / (scale * 20.0), q.yz / (scale * 0.15)));
  strokes *= smoothstep(0.5, 0.95, lies);
  paint += strokes * 0.16;
  roughnessFactor = clamp(roughnessFactor * (1.0 + strokes * 0.45), 0.05, 1.0);
#elif PATTERN == PLIES
  // Judged a little below the face: the outer face itself may lie just where a ply that is not there any more would start.
  float deep = abs(q.x - m.x * ${EVEN.toFixed(3)}) / scale + 0.5, ply = floor(deep), f = deep - ply, w = change(deep);
  bool second = mod(outer - ply, 2.0) > 0.5; // counted from the outer one
  float edge = clamp(0.5 + (ply < 0.5 ? 1.0 - f : min(f, 1.0 - f)) / max(w, 1e-4), 0.0, 1.0); // how much of the pixel this ply fills
  float share = mix(second ? edge : 1.0 - edge, 0.5, smoothstep(0.5, 1.5, w));
  diffuseColor.rgb = mix(diffuseColor.rgb, dark, share * strength);
  vec3 wood = vec3(second ? q.zy : q.yz, q.x); // along the fibres, across them, through the ply
  paint += fine(wood / vec3(40.0, 1.6, 1.6) + ply * 17.0) * 0.16 + fine(wood / vec3(12.0, 0.25, 0.25) + ply * 17.0) * 0.2; // mm
#else
  // A cloth lies on the face: u runs along the warp, v across it. A face across the warp takes the two other axes.
  vec3 a = abs(m);
  int flat_ = a.x > a.y && a.x > a.z ? 0 : a.y > a.z ? 1 : 2;
  vec2 uv = (flat_ == 0 ? q.yz : flat_ == 1 ? q.xz : q.xy) / scale, cell = floor(uv), f = (uv - cell) * 2.0 - 1.0, w = change(uv);
  float seen = 1.0 - smoothstep(0.12, 0.35, max(w.x, w.y));
  bool warp = mod(cell.x + cell.y, 2.0) < 0.5; // which thread lies on top here
  vec2 g = warp ? f.yx : f; // g.x: across this thread, g.y: along it, from where it comes up to where it goes down
#if PATTERN == WEAVE
  // The threads turn away from the light, on average by 6 %: made up for in the tint.
  vec2 rise2 = vec2(-g.x, -0.8 * g.y) * 0.7 * seen;
  if (warp) rise2 = rise2.yx;
  raised = frame * (flat_ == 0 ? vec3(0.0, rise2) : flat_ == 1 ? vec3(rise2.x, 0.0, rise2.y) : vec3(rise2, 0.0));
  float thread = hash(vec3(warp ? cell.y : cell.x, warp ? 1.0 : 2.0, 9.0)) - 0.5, hollow = g.x * g.x * g.x * g.x + 0.6 * g.y * g.y * g.y * g.y;
  paint += seen * (0.14 * thread + 0.45 * (0.46 - hollow));
#else
  // Bundles of glass under the mask: only their brightness shows, and the resin between them.
  paint += seen * ((warp ? 0.05 : -0.05) + 0.16 * (0.111 - g.x * g.x * g.x * g.x * g.x * g.x * g.x * g.x));
#endif
#endif
  tint *= mix(vec3(1.0), paint, strength);
  slope += raised * strength;
  roughnessFactor = mix(plain, roughnessFactor, strength);
#if defined(USE_ANISOTROPY) && (PATTERN == GRAIN || PATTERN == BRUSHED)
  groove = frame[0] - n * dot(n, frame[0]);
#endif
}
#endif
`;

const SURFACE = /* glsl */`
{
  vec3 n = normalize(vBodyNormal), tint = vec3(1.0), slope = vec3(0.0);
  ${LAYERS}
  ${PATTERN}
  diffuseColor.rgb *= tint;
  slope -= n * dot(n, slope);
  normal = normalize(normalMatrix * (n - slope));
  #ifdef DOUBLE_SIDED
  normal *= faceDirection;
  #endif
}
`;

// The highlight is drawn out across the grooves: there the surface is rougher (as `anisotropyRotation` would say it for
// a body with texture coordinates, which ours do not have).
const GROOVES = /* glsl */`
#ifdef USE_ANISOTROPY
{
  float lies = length(groove);
  material.anisotropy *= smoothstep(0.05, 0.4, lies);
  material.alphaT = mix(pow2(material.roughness), 1.0, pow2(material.anisotropy));
  vec3 any = abs(nonPerturbedNormal.z) < 0.9 ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
  material.anisotropyB = normalize(lies > 1e-3 ? normalMatrix * groove : cross(nonPerturbedNormal, any));
  material.anisotropyT = cross(material.anisotropyB, nonPerturbedNormal);
}
#endif
`;

// Three.js looks the room up in a single direction for a drawn-out highlight, so a lamp of the room is seen in the
// whole face or not at all. This is the mean over the directions that the sides of a groove point to.
const STREAK = /* glsl */`
#if defined(USE_ANISOTROPY) && defined(USE_ENVMAP)
vec3 streak(const in vec3 view, const in vec3 n, const in PhysicalMaterial material) {
  vec3 sum = vec3(0.0);
  float all = 0.0, spread = sqrt(max(0.0, pow2(material.alphaT) - pow2(pow2(material.roughness)))); // only what the grooves add
  for (int i = -3; i <= 3; i++) {
    float side = float(i) * 0.5, weight = pow(1.0 + side * side, -1.5);
    sum += weight * getIBLRadiance(view, normalize(n + material.anisotropyT * side * spread), max(material.roughness, 0.35));
    all += weight;
  }
  return sum / all;
}
#endif
`;
const ROOM = chunk('lights_fragment_maps', [['getIBLAnisotropyRadiance( geometryViewDir, geometryNormal, material.roughness, material.anisotropyB, material.anisotropy )', 'streak(geometryViewDir, geometryNormal, material)']]);

/** The kinds as numbers, for the preprocessor. */
const KINDS = { grain: 1, brushed: 2, weave: 3, board: 4, plies: 5 };
const NUMBERS = Object.fromEntries(Object.entries(KINDS).map(([kind, n]) => [kind.toUpperCase(), n]));

/** Put the code into the program of a material; its `defines` and uniforms say what is drawn. */
export function carve(shader) {
  shader.vertexShader = put(shader.vertexShader, [['void main() {', VERTEX]]);
  shader.fragmentShader = put(shader.fragmentShader, [
    ['void main() {', `${DECLARED}${STREAK}\nvoid main() {`],
    ['#include <normal_fragment_maps>', `#include <normal_fragment_maps>\n${SURFACE}`],
    ['#include <lights_physical_fragment>', `#include <lights_physical_fragment>\n${GROOVES}`],
    ['#include <lights_fragment_maps>', ROOM],
  ]);
}

/**
 * What `carve` needs to know, or null when the look has neither layers nor a pattern.
 * @param {{ color, layers, pattern }} look
 * @param {{ rise: number, along: number }} axes 0, 1 or 2: where the layers and the pattern point in the body
 * @param {THREE.Box3} box of the body, mm
 */
export function relief({ color, layers, pattern }, { rise, along }, box) {
  if (!layers && !pattern) return null;
  const unit = (axis) => new THREE.Vector3().setComponent(axis, 1), defines = {}, uniforms = {};
  if (layers) {
    defines.LAYERS = '';
    Object.assign(uniforms, { rise: { value: unit(rise) }, layer: { value: new THREE.Vector2(layers.heightMm, layers.strength) } });
  }
  if (pattern) {
    Object.assign(defines, NUMBERS, { PATTERN: KINDS[pattern.kind] });
    const size = box.getSize(new THREE.Vector3()), middle = box.getCenter(new THREE.Vector3());
    // Across the pattern: first the wider side. The heart of the tree lies below the middle of the wider face, so that
    // this face shows long flames and the end shows arcs.
    const [a, b] = [0, 1, 2].filter((axis) => axis !== along), [wide, thin] = size.getComponent(b) - size.getComponent(a) < EVEN ? [a, b] : [b, a];
    if (pattern.kind === 'grain') middle.setComponent(thin, box.min.getComponent(thin) - pattern.scaleMm * 5);
    Object.assign(uniforms, { frame: { value: new THREE.Matrix3().setFromMatrix4(new THREE.Matrix4().makeBasis(unit(along), unit(wide), unit(thin))) }, middle: { value: middle }, scale: { value: pattern.scaleMm }, strength: { value: pattern.strength ?? 1 } });
    if (pattern.kind === 'plies') Object.assign(uniforms, { dark: { value: new THREE.Color(pattern.darkColour ?? color) }, outer: { value: Math.max(0, Math.ceil((size.getComponent(along) / 2 - EVEN) / pattern.scaleMm - 0.5)) } });
  }
  return { defines, uniforms };
}
