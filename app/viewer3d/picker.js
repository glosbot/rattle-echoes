// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What lies under a point of the page: rays through the parts, with everything that hides or cuts them.
import * as THREE from '../vendor/three/build/three.module.js';

const V3 = THREE.Vector3;

export class Picker {
  constructor(viewer) { this.viewer = viewer; }

  /** The ray from the eye through a point of the page, in the scene. */
  ray(clientX, clientY) {
    const { surface, navigation } = this.viewer, r = surface.getBoundingClientRect(), cam = navigation.camera;
    const x = ((clientX - r.left) / r.width) * 2 - 1, y = 1 - ((clientY - r.top) / r.height) * 2;
    const origin = new V3(x, y, -1).unproject(cam);
    return new THREE.Ray(origin, new V3(x, y, 1).unproject(cam).sub(origin).normalize());
  }

  /**
   * The first part on a ray, behind the section plane. On a cut face `face` is null. Where two builds have the same
   * face, that of the main one.
   * @param {{ through?: boolean, ghosts?: boolean }} how through: leave out the parts that are seen through; ghosts: take them too
   */
  cast(ray, { through = false, ghosts = false } = {}) {
    const { viewer } = this;
    viewer._settle();
    if (viewer.dirty.cut) viewer._cutParts();
    const { plane } = viewer, { origin, direction } = ray, entry = new V3(), found = [];
    let start = 0, far = Infinity;
    if (plane) {
      const height = plane.distanceToPoint(origin), slope = plane.normal.dot(direction);
      if (height < 0 && slope <= 0) return null;
      if (height < 0) start = -height / slope; else if (slope < 0) far = height / -slope;
    }
    for (const o of viewer.objects.values()) {
      if (!viewer._shown(o) || (!ghosts && viewer._ghosted(o)) || (through && o.mesh.userData.clear)) continue;
      const at = ray.intersectBox(o.box, entry);
      if (at) found.push([o.box.containsPoint(origin) ? 0 : at.distanceTo(origin), o]);
    }
    found.sort((a, b) => (a[1].layer === 'other') - (b[1].layer === 'other') || a[0] - b[0]);
    const along = new V3(), turn = new THREE.Matrix3(); // not made unit length, so distances stay in scene mm
    const steep = ({ normal, object }) => Math.max(0.05, Math.abs(normal.clone().applyNormalMatrix(turn.getNormalMatrix(object.mesh.matrixWorld)).dot(direction)));
    let best = null;
    for (const [enter, o] of found) {
      const end = best && o.layer !== best.object.layer ? far - viewer.tolerance / steep(best) : far;
      if (enter > end) continue;
      const hit = o.part.bvh.raycast(origin.clone().applyMatrix4(o.inverse), along.copy(direction).applyMatrix3(turn.setFromMatrix4(o.inverse)), start, end);
      if (!hit) continue;
      best = { object: o, ...hit, back: hit.back !== o.mirrored };
      far = hit.distance;
      if (start && o.cap && best.back) { best.cut = true; break; } // the plane lies inside this part, so nothing is before it
    }
    if (!best) return null;
    if (best.cut) return { object: best.object, distance: start, point: ray.at(start, new V3()), normal: plane.normal.clone().negate(), face: null };
    best.point = ray.at(best.distance, new V3());
    best.normal.applyNormalMatrix(new THREE.Matrix3().getNormalMatrix(best.object.mesh.matrixWorld));
    if (best.normal.dot(direction) > 0) best.normal.negate(); // the inside of an open part
    best.face = best.object.part.faces[best.triangle];
    return best;
  }

  /** The visible parts within some pixels of a ray. */
  near(ray, pixels) {
    const { viewer } = this, middle = new V3(), box = new THREE.Box3();
    return [...viewer.objects.values()].filter((o) => viewer._shown(o) && !viewer._ghosted(o)
      && ray.intersectsBox(box.copy(o.box).expandByScalar(viewer.navigation.pixelAt(o.box.getCenter(middle)) * pixels * 1.5)));
  }

  /** Whether a point on a part is in the picture, not behind another face. */
  seen(point) {
    const { display: { mode }, navigation: nav, bounds } = this.viewer, ray = new THREE.Ray();
    if (mode === 'wireframe' || mode === 'xray') return true;
    if (nav.projection === 'perspective') ray.set(nav.camera.position, point.clone().sub(nav.camera.position).normalize());
    else ray.set(point.clone().addScaledVector(nav.toEye, bounds.radius * 4), nav.toEye.clone().negate());
    const hit = this.cast(ray, { through: true });
    return !hit || hit.distance > ray.origin.distanceTo(point) - 0.05 - nav.pixelAt(point) * 1.5;
  }
}
