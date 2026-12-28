// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The ground of the realistic view: nothing is seen of it but the light that the parts take from it.
import * as THREE from '../vendor/three/build/three.module.js';

import { MAIN_LIGHT, onFace } from './room.js';

const UP = new THREE.Vector3(0, 0, 1), mean = ([r, g, b]) => (r + g + b) / 3;
const ALL = mean(onFace(UP)), MAIN = mean(MAIN_LIGHT.colour) * MAIN_LIGHT.towards.z; // the light on it, over pi, and that of the main lamp

const VERTEX = /* glsl */`
#include <common>
#include <shadowmap_pars_vertex>
varying vec2 vUv;
void main() {
  vUv = uv;
  vec3 transformedNormal = normalMatrix * vec3(0.0, 0.0, 1.0);
  vec4 worldPosition = modelMatrix * vec4(position, 1.0);
  #include <shadowmap_vertex>
  gl_Position = projectionMatrix * viewMatrix * worldPosition;
}`;

const FRAGMENT = /* glsl */`
#define SPREAD 0.12  // half the angle of the light that one shadow stands for, as a slope
#define WIDEST 0.05  // of the picture of the shadow: how far it goes at most
#include <common>
#include <packing>
#include <lights_pars_begin>
#include <shadowmap_pars_fragment>
varying vec2 vUv;
uniform sampler2D map; // seen from below, in the middle of this square
uniform float wide;    // of this square, times that of the map
uniform float strength, resting, seed, across, deep;
/**
 * The shadow in one of the pictures that a resting one is made of. Each stands for all light from around its direction, so
 * it is the softer the higher the part is that throws it: every pixel looks at another place of it.
 */
float soft(sampler2D depths, vec4 at) {
  float turn = 6.2832 * fract(52.9829189 * fract(dot(gl_FragCoord.xy + 5.588238 * seed, vec2(0.06711056, 0.00583715)))), out_ = sqrt(fract(turn * 7.3 + seed * 0.7549));
  vec3 p = at.xyz / at.w;
  if (max(max(abs(p.x - 0.5), abs(p.y - 0.5)), p.z - 0.5) > 0.5) return 0.0; // beside the picture of the shadow
  vec2 to = vec2(cos(turn), sin(turn)) * out_ * WIDEST;
  float there = unpackRGBAToDepth(texture2D(depths, p.xy + to));
  if (there >= p.z) there = unpackRGBAToDepth(texture2D(depths, p.xy));
  if (there >= p.z) return 0.0;
  to *= min(1.0, (p.z - there) * deep * SPREAD / (across * WIDEST));
  return step(unpackRGBAToDepth(texture2D(depths, p.xy + to)), p.z);
}
void main() {
  float lost = 0.0;
  #if NUM_DIR_LIGHT_SHADOWS > 0
  vec3 up = (viewMatrix * vec4(0.0, 0.0, 1.0, 0.0)).xyz;
  DirectionalLight light;
  DirectionalLightShadow dark;
  #pragma unroll_loop_start
  for ( int i = 0; i < NUM_DIR_LIGHT_SHADOWS; i ++ ) {
    light = directionalLights[ i ];
    dark = directionalLightShadows[ i ];
    lost += dot(light.color, vec3(1.0 / 3.0)) * max(0.0, dot(light.direction, up)) * 
      (resting > 0.5 ? soft(directionalShadowMap[ i ], vDirectionalShadowCoord[ i ]) : 1.0 - getShadow(directionalShadowMap[ i ], dark.shadowMapSize, dark.shadowIntensity, dark.shadowBias, dark.shadowRadius, vDirectionalShadowCoord[ i ]));
  }
  #pragma unroll_loop_end
  #endif
  vec2 at = (vec2(1.0 - vUv.x, vUv.y) - 0.5) * wide + 0.5;
  float under = max(abs(at.x - 0.5), abs(at.y - 0.5)) < 0.5 ? texture2D(map, at).r : 0.0;
  lost = lost / ${(Math.PI * ALL).toFixed(4)} + (1.0 - resting) * ${(1 - MAIN / ALL).toFixed(4)} * under;
  float edge = 1.0 - smoothstep(0.7, 1.0, 2.0 * length(vUv - 0.5));
  gl_FragColor = vec4(vec3(0.0), min(1.0, lost) * strength * edge);
}`;

/**
 * @param {object} under how it is mixed with what is drawn before it
 * @param {THREE.Texture} map the parts from below, the darker the closer they are, for a picture of something that moves
 * @param {object} light the uniforms of `RoomLight`: in the pictures that a resting one is made of the shadows say it all
 */
export function floorMaterial(under, map, light) {
  const uniforms = { ...THREE.UniformsUtils.clone(THREE.UniformsLib.lights), map: { value: map }, wide: { value: 1 }, strength: { value: 1 }, ...light };
  return new THREE.ShaderMaterial({ ...under, side: THREE.FrontSide, lights: true, vertexShader: VERTEX, fragmentShader: FRAGMENT, uniforms });
}
