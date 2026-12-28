// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Passes that work on a whole picture: a square over all of it, and a material that computes each of its points.
import * as THREE from '../vendor/three/build/three.module.js';

export const QUAD_VERTEX = 'varying vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }';

/** The material of a pass; `vUv` runs from 0 to 1 over the picture. */
export function pass(fragmentShader, uniforms, vertexShader = QUAD_VERTEX) { return new THREE.ShaderMaterial({ vertexShader, fragmentShader, uniforms, depthTest: false, depthWrite: false }); }

export class Quad {
  constructor(renderer) {
    this.renderer = renderer;
    this.mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2));
    this.mesh.frustumCulled = false;
    this.camera = new THREE.Camera();
  }

  /** Compute `target` (null: the canvas) with the material of a pass. */
  draw(material, target) {
    this.mesh.material = material;
    this.renderer.setRenderTarget(target);
    this.renderer.render(this.mesh, this.camera);
  }

  dispose() { this.mesh.geometry.dispose(); }
}
