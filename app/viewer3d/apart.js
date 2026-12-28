// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The assembly pulled apart: how far each part is on its path, and the camera that goes along and keeps all parts in view.
import * as THREE from '../vendor/three/build/three.module.js';
import { AWAY, EDGE } from './columns.js';
import { explosion } from './explode.js';
import { extremes } from './extremes.js';
import { notWhenIdle, whenIdle } from './idle.js';

const DAMPED = 7;     // the movement is at 0.7 % of its way after this many times that of its spring
const THERE = 5e-4;   // of the whole movement: nearer than this it has arrived
const FRAME = 50;     // ms; a slower picture does not make the parts jump further than in this time
const SHAPES = [0.35, 2.5]; // width to height: the parts are laid out for no narrower and no wider room
const OTHER = 1.25;  // times: from this difference in the shape of the room on, the parts are laid out again
const FLAT = 0.1;    // of the perspective is left when the parts are fully apart: they are laid out for parallel lines of sight, and at the ends of a tall stack a wide angle would see one part behind the other
const NAMED = 0.15;   // of the movement, in which the names come and make their room beside the parts

export class Apart {
  constructor(viewer) {
    this.viewer = viewer;
    this.to = 0;        // 0 assembled, 1 fully apart: as it was asked for
    this.now = 0;       // as it is shown
    this.speed = 0;     // per ms
    this.run = null;    // the movement from one to the other: { rate per ms, last: time of the last picture }
    this.forget();
  }

  /** Whether the parts can be pulled apart. For the hundreds of a scene that was joined their ways out take minutes to find. */
  get offered() { return ![...this.viewer.objects.values()].some(({ part }) => part.layered); }

  /** The set of parts changed: the paths have to be found again. */
  forget() {
    this.paths = this.search = null;
    this.known = {}; // how they come off, which does not depend on the picture
  }

  /** Width to height of the room for the parts, between the names and above the toolbar. */
  get shape() {
    const { stage: { width, height }, names, toolbar } = this.viewer, wide = width - 2 * (names?.on ? names.most + AWAY + EDGE : 0), high = height - (toolbar?.height ?? 0);
    return Math.min(SHAPES[1], Math.max(SHAPES[0], wide / Math.max(1, high)));
  }

  /** The picture may have another shape now. While the parts are apart they stay as they are. */
  reshape() {
    if (this.now || !this.paths || Math.max(this.shape / this.shaped, this.shaped / this.shape) < OTHER) return;
    this.paths = null;
    this.prepare();
  }

  /** Make the search in the parts ready while nothing else is to do, so that the mouse finds it, and the paths. */
  prepare() {
    notWhenIdle(this.idle);
    this.idle = whenIdle((left) => {
      for (const { part } of this.viewer.objects.values()) if (!part.bvh.finish(() => left.timeRemaining() < 1)) return this.prepare();
      if (!this.find(() => left.timeRemaining() > 2)) this.prepare();
    });
  }

  /**
   * Find the paths of the parts, unless they are known.
   * @param {() => boolean} more whether there still is time for a next piece of the work
   * @returns {boolean} whether they are known now
   */
  find(more = () => true) {
    if (!this.offered) this.paths = new Map(); // all stay where they are
    if (this.paths) return true;
    const same = Map.groupBy(this.viewer.objects.values(), (o) => o.base); // a body goes the same way in both builds
    this.search ??= this._work([...same.values()].map((of) => ({ part: of[0].part, matrix: of[0].scene, box: of.reduce((box, o) => box.union(o.home), new THREE.Box3()) })));
    while (more()) {
      const { done, value } = this.search.next();
      if (!done) continue;
      this.paths = new Map([...same.keys()].map((base, i) => [base, value[i]]));
      this.search = null;
      return true;
    }
    return false;
  }

  *_work(parts) {
    this.shaped = this.shape;
    const paths = yield* explosion(parts, this.shaped, this.known);
    for (const { part } of parts) { extremes(part); yield; } // the names ask for them
    return paths;
  }

  /** Write how far a part is from its assembled place; a new part stands there until the paths are found again. */
  offset(o) {
    o.offset.set(0, 0, 0);
    if (this.now) this.paths?.get(o.base)?.forEach((leg, i, { length }) => o.offset.addScaledVector(leg, Math.min(1, Math.max(0, this.now * length - i))));
  }

  /** How far the names have come, 0 to 1. */
  get named() { return Math.min(1, this.now / NAMED); }

  /** As `Viewer3D.setExplode`. */
  set(to, over = 0) {
    this.to = Math.min(1, Math.max(0, to));
    this.reshape();
    if (over && !this.viewer.still) return void (this.run = { rate: DAMPED / over, last: this.run?.last ?? null });
    this.run = null;
    this.speed = 0;
    if (this.to !== this.now) this._show(this.to, 1);
  }

  /** Go on with the movement. @returns {boolean} whether it needs more pictures */
  step(now) {
    const { run } = this;
    if (!run) return false;
    const dt = Math.min(FRAME, now - (run.last ?? now)), off = this.now - this.to, push = this.speed + run.rate * off, left = Math.exp(-run.rate * dt);
    run.last = now;
    // A spring without overshoot: it starts softly, ends softly, and takes a new aim on its way without a jerk.
    const next = Math.min(1, Math.max(0, this.to + (off + push * dt) * left));
    this.speed = (push - run.rate * (off + push * dt)) * left;
    if (dt && Math.abs(next - this.to) < THERE) this.set(this.to);
    else if (dt) this._show(next, 1 - left);
    return !!this.run;
  }

  _show(now, share) {
    this.along(() => {
      this.now = now;
      this.viewer.navigation.deep = this.viewer.deep * (1 - (1 - FLAT) * now);
      this.viewer.dirty.places = true;
      this.viewer._changed();
    }, { share });
  }

  /**
   * Do something that moves parts or takes room, and let the camera go along: the parts, or those in the focus, are seen
   * after it as before. Parts that were out of the picture come into it, except while some have the focus.
   * @param {{ share?: number, animate?: boolean, fitted?: boolean }} how share: how much of what is out of the picture comes into it
   *   now, 0 to 1; fitted: only a view that the parts just fill goes along, and one that the user chose stays as it is
   */
  along(change, { share = 1, animate = false, fitted = false } = {}) {
    const { viewer } = this, { navigation, focus } = viewer;
    viewer._settle(); // first, as this shows the state of the toolbar, and its bars let the camera go along, too
    const ids = focus.ids ? [...focus.ids] : undefined, goal = navigation.tween?.to ?? navigation.view;
    const from = navigation.framing(ids, goal.azimuth, goal.elevation);
    let size = goal.distance / from.distance;
    const aside = goal.focus.clone().sub(from.focus).divideScalar(from.distance);
    change();
    if (fitted && Math.abs(size - 1) + aside.length() > 1e-3) return;
    if (!viewer._corners(ids).length || viewer.refit) return; // nothing to look at, or it is looked at when the viewer gets its size
    if (!ids) {
      size += Math.max(0, 1 - size) * share;
      aside.multiplyScalar(1 - share);
    }
    const to = navigation.framing(ids, goal.azimuth, goal.elevation), view = { focus: to.focus.addScaledVector(aside, to.distance), distance: to.distance * size };
    if (navigation.tween) Object.assign(navigation.tween.to, view);
    else navigation.go(view, animate);
  }
}
