// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The material of the faces in the shaded modes, from the look of a part.
import * as THREE from '../vendor/three/build/three.module.js';

import { axisOf } from './looks.js';
import { carve, relief } from './relief.js';
import { chunk, put } from './shaders.js';

const BENT = 0.3;       // mm a clear part shifts what is behind it at most: a sign of plastic, not its refraction
const MIRROR = 0.8;     // of the light that a clear part would mirror: the room of the studio is not what is around it
const COAT_ROUGH = 0.05; // of a clear coat; the library does not state it, a coat is smooth
const FUZZ_ROUGH = 0.5; // of the sheen of cloth, likewise
/** Brightness of a white sheet that stands upright before the viewer in the light of the stage, measured: an emission of strength 1. */
const SHEET = 0.9;

// The lamps of the studio are points, real ones are not. Two kinds of surface mirror them as if they were rougher: clear
// ones, where on a fine relief a sharp mirror image is thinner than a pixel and breaks into white streaks, and grooved
// ones, where it is drawn out and would burn a whole face white. The room, and what is seen through, stay sharp.
const LAMPS = /* glsl */`
float smoothness = material.roughness;
#ifdef CLEAR
material.roughness = max(smoothness, 0.3);
#elif defined(USE_ANISOTROPY)
material.roughness = max(smoothness, 0.6);
material.alphaT = mix(pow2(material.roughness), 1.0, pow2(material.anisotropy));
#endif`;
const ROOM = /* glsl */`
#ifndef CLEAR
material.roughness = smoothness;
#ifdef USE_ANISOTROPY
material.alphaT = mix(pow2(material.roughness), 1.0, pow2(material.anisotropy));
#endif
#endif`;
const METAL = 1.8; // times the room in a metal that is not rough: it shows nothing but the room, which is dark beside the lamps of the stage. A rough one is lit by these
const CLEAN = 0.28; // roughness up to which a metal shows an image of what is around it. It gets surroundings of its own: see studio.js
// Towards its outline a clear body bends the light so far that it comes from elsewhere, mostly from darker places.
const RIM = 0.45; // of the light that is lost at the outline itself
// The way of the light is that of a straight ray. Near an edge that is short, but there a real body bends slanted light
// inwards and mirrors it on its back, so it goes at least about this share of the body's shortest side.
const WITHIN = 0.6;
// With a way through the part, light takes on the colour of the absorption on that way and the surface adds none.
// Without one the colour of the look tints the light at the surface, as the base colour of glTF does.
// Three.js takes the direction to the camera for the view here, which is wrong without perspective.
const THROUGH = chunk('transmission_fragment', [['material.roughness, material.diffuseColor', 'smoothness, passing'], ['normalize( cameraPosition - pos )', 'inverseTransformDirection(geometryViewDir, viewMatrix)']]);
const PASSING = /* glsl */`
#ifdef ABSORBS
float slanted = 1.0 - pow2(saturate(dot(geometryNormal, geometryViewDir))), direct = max(0.0, texelFetch(tPath, ivec2(gl_FragCoord.xy), 0).r);
vec3 passing = pow(absorbed, vec3(length(vec2(direct, within * slanted)) / absorbedOver));
#else
vec3 passing = diffuseColor.rgb;
#endif
passing *= 1.0 - ${RIM} * pow(1.0 - saturate(dot(geometryNormal, geometryViewDir)), 3.0);`;

// In the realistic view a part mirrors the room, lamps and all, and the lights are lamps of that room: they add no mirror
// image of their own. Their light comes scattered, and so does the other light of the room, which is therefore not taken
// from the image a second time.
const ROOM_LIGHT = `${chunk('lights_physical_pars_fragment', [['reflectedLight.indirectDiffuse += diffuse * cosineWeightedIrradiance;', '']])}
void RE_Direct_Room(const in IncidentLight directLight, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in PhysicalMaterial material, inout ReflectedLight reflectedLight) {
  reflectedLight.directDiffuse += saturate(dot(geometryNormal, directLight.direction)) * directLight.color * BRDF_Lambert(material.diffuseColor);
}
#undef RE_Direct
#define RE_Direct RE_Direct_Room
uniform float resting;`;
// A lamp that stands in the scene is no point: right beside it, it is not brighter than at this distance.
export const LAMPS_NEAR = chunk('lights_pars_begin', [['max( pow( lightDistance, decayExponent ), 0.01 )', 'max( pow( lightDistance, decayExponent ), 640000.0 )']]); // 800 mm
// A face looks for its shadow a little way off itself. That of a closed body throws none on the side of the lamp, so there
// that way is short. One with both sides does: it looks on the side of the lamp, farther than the soft edge of the shadow reaches.
const SHADOW = chunk('shadowmap_vertex', [['shadowWorldNormal * directionalLightShadows[ i ].shadowNormalBias', /* glsl */`shadowWorldNormal * directionalLightShadows[ i ].shadowNormalBias
#ifdef DOUBLE_SIDED
* -sign(dot(shadowWorldNormal, vec3(directionalShadowMatrix[ i ][0].z, directionalShadowMatrix[ i ][1].z, directionalShadowMatrix[ i ][2].z))) * (1.0 + 1.5 * directionalLightShadows[ i ].shadowRadius)
#endif
`]]);
// The shadows of a resting picture are complete, but a mirror image has none: only there corners are darkened afterwards.
// Where a face mirrors next to nothing the renderer can find a little less than that.
const MIRRORED = /* glsl */`
#include <opaque_fragment>
gl_FragColor.a *= mix(1.0, clamp(max3(totalSpecular) / max(1e-6, max3(outgoingLight)), 0.0, 1.0), resting);`;

/** Three.js calls it with `this` = the material. The same function for every skin: the programs differ by `defines` alone. */
function compile(shader) {
  Object.assign(shader.uniforms, this.userData.uniforms);
  if ('RELIEF' in this.defines) carve(shader);
  if ('CLEAR' in this.defines) {
    shader.fragmentShader = put(shader.fragmentShader, [
      ['void main() {', '#ifdef ABSORBS\nuniform sampler2D tPath; uniform vec3 absorbed; uniform float absorbedOver, within;\n#endif\nvoid main() {'],
      ['#include <transmission_fragment>', `${PASSING}\n${THROUGH}`],
    ]);
  }
  if ('CLEAR' in this.defines || this.anisotropy > 0) {
    shader.fragmentShader = put(shader.fragmentShader, [['#include <lights_fragment_begin>', `${LAMPS}\n#include <lights_fragment_begin>\n${ROOM}`]]);
  }
  if ('METAL' in this.defines) shader.fragmentShader = put(shader.fragmentShader, [['#include <lights_fragment_end>', `radiance *= mix(1.0, ${METAL.toFixed(2)}, metalnessFactor * (1.0 - smoothstep(0.2, 0.6, material.roughness)));\n#include <lights_fragment_end>`]]);
  if ('ROOM' in this.defines) shader.vertexShader = put(shader.vertexShader, [['#include <shadowmap_vertex>', SHADOW]]);
  if ('ROOM' in this.defines) shader.fragmentShader = put(shader.fragmentShader, [['#include <lights_pars_begin>', LAMPS_NEAR], ['#include <lights_physical_pars_fragment>', ROOM_LIGHT], ...('MIRRORS' in this.defines ? [['#include <opaque_fragment>', MIRRORED]] : [])]);
  // Light of its own does not go away in corners: the last pass takes the occlusion times alpha.
  if ('GLOWS' in this.defines) shader.fragmentShader = put(shader.fragmentShader, [['#include <opaque_fragment>', '#include <opaque_fragment>\ngl_FragColor.a *= 1.0 - max3(emissive) / max(1e-6, max3(max(emissive, outgoingLight)));']]);
}

/**
 * @param {object} base what every material of a face has: stencil, side, opacity
 * @param {object} look as `readLook` gives it; one of a scene has only color, roughness, metalness and transmission
 * @param {THREE.Box3|null} box of the part in its own axes, for layers, patterns and absorption
 * @param {{ value: THREE.Texture }} path the way of the light through clear parts, mm
 * @param {THREE.Texture|null} studio what a polished metal mirrors; null: the room, as all other parts
 * @param {{ value: number }|null} resting for the realistic view: 1 in the pictures that a resting one is made of
 */
export function skin(base, look, box, path, studio, resting = null) {
  const { color, roughness, metalness, transmission, ior = 1.5, coat = 0, sheen = 0, anisotropy = 0, absorption, emission, layers, pattern, opacity } = look;
  const m = new THREE.MeshPhysicalMaterial({ ...base, color, roughness, metalness, ior, anisotropy, clearcoat: coat, clearcoatRoughness: COAT_ROUGH });
  m.userData.uniforms = {};
  const add = ({ defines, uniforms = {} }) => { Object.assign(m.defines, defines); Object.assign(m.userData.uniforms, uniforms); };
  if (sheen > 0) Object.assign(m, { sheen, sheenRoughness: FUZZ_ROUGH, sheenColor: new THREE.Color(color).lerp(new THREE.Color(0xffffff), 0.3) });
  if (emission?.strength > 0) {
    Object.assign(m, { emissive: new THREE.Color(emission.colour), emissiveIntensity: emission.strength * SHEET });
    if (opacity === 1) add({ defines: { GLOWS: '' } });
  }
  if (transmission > 0) {
    Object.assign(m, { transmission, metalness: 0, thickness: BENT, specularIntensity: MIRROR });
    add({ defines: { CLEAR: '' } });
    m.userData.absorbs = !!absorption; // the stage draws the way through the part for it
    if (absorption) add({ defines: { ABSORBS: '' }, uniforms: { tPath: path, absorbed: { value: new THREE.Color(absorption.colour) }, absorbedOver: { value: absorption.distanceMm }, within: { value: ior > 1 ? WITHIN * Math.min(...box.getSize(new THREE.Vector3()).toArray()) : 0 } } });
  }
  const carved = relief(look, { rise: layers && axisOf(layers.direction, box), along: pattern && axisOf(pattern.direction, box) }, box);
  if (carved) add({ ...carved, defines: { ...carved.defines, RELIEF: '' } });
  if (resting) add({ defines: { ROOM: '', ...(opacity === 1 && { MIRRORS: '' }) }, uniforms: { resting } });
  else if (m.metalness > 0.5 && roughness <= CLEAN && !anisotropy) m.envMap = studio; // grooves draw the image out until none is left
  else if (m.metalness > 0) add({ defines: { METAL: '' } });
  m.onBeforeCompile = compile;
  return m;
}
