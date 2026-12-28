// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The light of the realistic view on the parts. While something moves: the main lamp with one soft shadow, and the light
// of the room from all sides. In a picture that rests, the room itself: every picture that `Rest` puts together is lit from
// one point of the main lamp and from one other direction, each with its shadows. Together they are soft shadows, and
// darkness where little of the room is seen. What a part mirrors is always the whole room.
import * as THREE from '../vendor/three/build/three.module.js';

import { allAround, lightPicture } from './halves.js';
import { ROOM } from './room.js';

const WIDE = 1024; // pixels around the horizon of the picture that is mirrored
const MAPS = [2048, 1024]; // points of the shadow of the main lamp and of the other light
const FAR = 8; // times the size of the parts: how far away from them their shadow is still seen on the ground

export class RoomLight {
  constructor(renderer, scene) {
    Object.assign(this, { renderer, scene, place: ROOM });
    this.environments = new Map([[ROOM, mirrored(renderer, ROOM.brightness)]]);
    const shadowed = (points, radius) => {
      const light = new THREE.DirectionalLight();
      light.castShadow = true;
      light.shadow.mapSize.set(points, points);
      light.shadow.radius = radius;
      light.shadow.autoUpdate = false;
      return light;
    };
    this.main = shadowed(MAPS[0], 3.5);
    this.other = shadowed(MAPS[1], 5);
    this.probe = ROOM.aroundProbe(); // the other light while something moves
    this.lights = [this.main, this.main.target, this.other, this.other.target, this.probe];
    for (const light of this.lights) { light.visible = false; light.layers.enableAll(); scene.add(light); }
    this.sphere = new THREE.Sphere(new THREE.Vector3(), 100);
    /**
     * For the materials. resting: 1 in the pictures that a resting one is made of; seed: the number of that picture;
     * across, deep: mm that the picture and the depth of a shadow go over
     */
    this.uniforms = { resting: { value: 0 }, seed: { value: 0 }, across: { value: 1 }, deep: { value: 1 } };
    this.stale = true;
    this.caster = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, side: THREE.BackSide }); // as three.js draws a shadow, to have the program early
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFShadowMap;
    renderer.shadowMap.autoUpdate = false;
  }

  /** What is mirrored. */
  get environment() { return this.environments.get(this.place); }

  /** Stand somewhere else. `place`: as `surroundings` of room.js makes it. */
  go(place) {
    if (place === this.place) return;
    this.place = place;
    if (!this.environments.has(place)) this.environments.set(place, mirrored(this.renderer, place.brightness));
    this.probe.sh.copy(place.aroundProbe().sh);
    this.stale = true;
  }

  /** Switch it on or off. */
  show(on) {
    for (const light of this.lights) light.visible = on;
    this.on = on;
  }

  /** The parts, or their places, changed. `sphere`: around all that are seen. */
  lay(sphere) {
    this.sphere.copy(sphere);
    this.stale = true;
  }

  /** The light for a picture of something that moves. */
  moving() {
    this.probe.intensity = 1;
    this.uniforms.resting.value = 0;
    this.other.intensity = 0;
    this._from(this.main, this.place.MAIN_LIGHT, this.stale);
    this.stale = false;
  }

  /** The light for one of the pictures of something that rests. a and b, 0 to 1, choose the two directions; `seed`: its number. */
  still(a, b, seed) {
    this.probe.intensity = 0;
    this.uniforms.resting.value = 1;
    this.uniforms.seed.value = seed;
    this.other.intensity = 1;
    this._from(this.main, { towards: this.place.onLamp(a, b), colour: this.place.MAIN_LIGHT.colour }, true);
    this._from(this.other, this.place.fromAround(b, a), true);
    this.stale = true; // the shadow is another one than that for a moving picture
  }

  _from(light, { towards, colour }, again) {
    const { center, radius } = this.sphere, { shadow } = light, { camera } = shadow, point = 2 * radius / shadow.mapSize.x;
    light.color.setRGB(...colour).multiplyScalar(Math.PI);
    light.target.position.copy(center);
    light.position.copy(center).addScaledVector(towards, radius * 2);
    if (!again) return;
    Object.assign(camera, { left: -radius, right: radius, top: radius, bottom: -radius, near: radius * 0.9, far: radius * (3 + FAR) });
    camera.updateProjectionMatrix();
    this.uniforms.across.value = radius * 2;
    this.uniforms.deep.value = camera.far - camera.near;
    // Only the far sides of the parts are drawn into the shadow, so a face hardly shades itself.
    shadow.normalBias = point;
    shadow.bias = -point / (camera.far - camera.near);
    shadow.needsUpdate = this.renderer.shadowMap.needsUpdate = true;
  }

  dispose() {
    for (const { shadow } of [this.main, this.other]) shadow.dispose();
    for (const environment of this.environments.values()) environment.dispose();
    this.caster.dispose();
  }
}

const known = new Map(); // brightness of a place -> its picture as numbers: another viewer does not work it out again
/** The picture of a place from all sides, as `lightPicture` takes it. */
export function lightNumbers(brightness) {
  const d = new THREE.Vector3();
  if (!known.has(brightness)) known.set(brightness, allAround(WIDE, (x, y, z, out) => brightness(d.set(x, y, z), out)));
  return known.get(brightness);
}

/** The room, or another place, as the renderer takes it for mirror images, blurred for every roughness. */
function mirrored(renderer, brightness) {
  const picture = lightPicture(lightNumbers(brightness), WIDE, WIDE / 2), made = new THREE.PMREMGenerator(renderer);
  picture.mapping = THREE.EquirectangularReflectionMapping;
  const target = made.fromEquirectangular(picture);
  picture.dispose();
  made.dispose();
  return target;
}
