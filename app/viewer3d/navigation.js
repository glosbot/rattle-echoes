// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Camera, mouse, touch pad and fingers, much as in Fusion. Z is up and stays up on the screen.
//   left drag, one finger: orbit about the point under it   right or middle drag, Shift + left drag, two fingers: pan
//   Shift + middle drag: orbit                              wheel, two fingers apart or together: zoom to that place
//   middle button twice: everything in the picture          touch pad: two fingers pan, with Shift orbit; a pinch zooms
import * as THREE from '../vendor/three/build/three.module.js';

const V3 = THREE.Vector3;
const FOV = 30;
const TAN = Math.tan(THREE.MathUtils.degToRad(FOV / 2));
const HALF_PI = Math.PI / 2;
const ISO = Math.atan(Math.SQRT1_2);

/** Azimuth (0: seen from the front, 90° from the right) and elevation of the standard views. */
export const VIEWS = {
  iso: [Math.PI / 4, ISO], front: [0, 0], right: [HALF_PI, 0], back: [Math.PI, 0], left: [-HALF_PI, 0], top: [0, HALF_PI], bottom: [0, -HALF_PI],
};

export class Navigation {
  /**
   * @param {HTMLElement} element takes the mouse
   * @param {{ pick(x, y): THREE.Vector3|null, sphere(): THREE.Sphere, corners(ids?): THREE.Vector3[],
   *   fit(): void, covered(): number, beside(): number, corner(): number[]|null, changed(): void, click(event): void, still: boolean }} owner
   */
  constructor(element, owner) {
    this.element = element;
    this.owner = owner;
    this.perspective = new THREE.PerspectiveCamera(FOV, 1, 1, 1000);
    this.orthographic = new THREE.OrthographicCamera(-1, 1, 1, -1, 1, 1000);
    this.camera = this.perspective;
    // The view: the point looked at, the distance to it, and the direction it is seen from.
    this.focus = new V3();
    this.distance = 300;
    this.deep = 1; // strength of the perspective, above 0: with less of it the camera stands further off with a smaller angle, and what is at the focus keeps its size
    [this.azimuth, this.elevation] = VIEWS.iso;
    this.right = new V3();
    this.up = new V3();
    this.toEye = new V3();
    this.pivot = null; // shown while the model is turned
    this.tween = null;
    this.zoom = null;
    this.aspect = 1;
    this.alone = false; // no controls lie over the picture
    this.height = 1;
    this._bind();
    this.update();
  }

  resize(width, height) {
    this.aspect = width / height;
    this.height = height;
    this.update();
  }

  _basis() {
    const { azimuth: a, elevation: e } = this;
    this.right.set(Math.cos(a), Math.sin(a), 0);
    this.toEye.set(Math.cos(e) * Math.sin(a), -Math.cos(e) * Math.cos(a), Math.sin(e));
    this.up.crossVectors(this.toEye, this.right);
  }

  /** Write the view into the camera. */
  update() {
    this._basis();
    const cam = this.camera, s = this.owner.sphere(), off = cam === this.perspective ? this.distance / this.deep : this.distance;
    cam.position.copy(this.focus).addScaledVector(this.toEye, off);
    cam.matrix.makeBasis(this.right, this.up, this.toEye).setPosition(cam.position);
    cam.matrix.decompose(cam.position, cam.quaternion, cam.scale);
    cam.up.copy(this.up);
    const depth = cam.position.clone().sub(s.center).dot(this.toEye), r = s.radius * 1.02 + 1e-3;
    if (cam === this.perspective) {
      cam.aspect = this.aspect;
      cam.fov = 2 * THREE.MathUtils.radToDeg(Math.atan(TAN * this.deep));
      cam.near = Math.max(depth - r, off * 0.02, 0.001);
      cam.far = Math.max(depth + r, cam.near * 2);
    } else {
      const h = this.distance * TAN;
      Object.assign(cam, { left: -h * this.aspect, right: h * this.aspect, top: h, bottom: -h, near: depth - r, far: depth + r });
    }
    cam.updateProjectionMatrix();
    cam.updateMatrixWorld();
  }

  setProjection(name) {
    this.camera = this[name];
    this.update();
    this.owner.changed();
  }

  /** Where it is seen from, as `go` takes it. */
  get view() { return { focus: this.focus.clone(), distance: this.distance, azimuth: this.azimuth, elevation: this.elevation }; }

  get projection() { return this.camera === this.perspective ? 'perspective' : 'orthographic'; }

  /** Size of one pixel in mm at a point of the scene. */
  pixelAt(point) {
    const d = this.camera === this.perspective ? this.camera.position.clone().sub(point).dot(this.toEye) * this.deep : this.distance;
    return 2 * TAN * Math.max(d, 1e-6) / this.height;
  }

  /**
   * Focus and distance that show the parts `ids`, or all visible parts, from a direction, above the toolbar and beside
   * the view cube; when `alone`, in the whole picture.
   * @param {(distance: number) => number} further makes the distance larger, for some room around the parts
   */
  framing(ids, azimuth = this.azimuth, elevation = this.elevation, further = (distance) => distance) {
    const corners = this.owner.corners(ids);
    if (!corners.length) return { focus: this.focus.clone(), distance: this.distance };
    const now = [this.azimuth, this.elevation];
    [this.azimuth, this.elevation] = [azimuth, elevation];
    this._basis();
    const { right, up, toEye } = this;
    const p = corners.map((c) => [c.dot(right), c.dot(up), c.dot(toEye)]);
    const middle = (k) => (Math.min(...p.map((q) => q[k])) + Math.max(...p.map((q) => q[k]))) / 2;
    const near = this.camera === this.perspective ? this.deep : 0; // near corners look larger: centre what is seen, not the box
    // The free part of the picture: its middle and half its height, where the whole picture goes from -1 to 1.
    const covered = this.alone ? 0 : this.owner.covered(); // more than all of it: the viewer is not shown yet
    const raise = covered < this.height ? Math.min(0.4, covered / this.height) : 0, half = (1 - raise) / 1.16;
    const broad = this.alone ? 1 / 1.16 : Math.max(0.4, Math.min(1 / 1.16, 1 - 2 * this.owner.beside() / (this.aspect * this.height))); // the same for its width; names stand in the margin
    const fit = (x, y, z) => {
      let d = 0;
      for (const q of p) {
        const high = q[1] - y, size = Math.max(Math.abs(q[0] - x) / this.aspect / broad, high / (half + raise), -high / (half - raise)) / TAN;
        d = Math.max(d, size + near * (q[2] - z));
      }
      return d;
    };
    let x = middle(0), y = middle(1);
    const z = middle(2);
    const centre = (distance) => {
      for (const k of [0, 1]) {
        // The two outermost corners, one on each side, get the same distance from the middle of the free part.
        const from = k ? y : x;
        let low = Infinity, high = -Infinity, a = 1, b = 1; // where they are seen, and how deep they lie; a plain loop, as this runs for every picture while parts move
        for (const q of p) {
          const depth = distance - near * (q[2] - z), seen = (q[k] - from) / depth;
          if (seen < low) { low = seen; a = depth; }
          if (seen > high) { high = seen; b = depth; }
        }
        const shift = (low + high - 2 * k * raise * TAN) / (1 / a + 1 / b);
        if (k) y += shift; else x += shift;
      }
    };
    let distance = fit(x, y, z);
    for (let i = 0; i < 10; i++) { centre(distance); distance = fit(x, y, z); }
    // What would still reach under the view cube is shown smaller, up to a third.
    const corner = !this.alone && this.owner.corner(); // the lower left one of the cube, in pixels
    if (corner) {
      const u = (corner[0] * 2 / this.height - this.aspect) * TAN, v = (1 - corner[1] * 2 / this.height) * TAN, up = v - raise * TAN;
      const under = (distance) => { // no line through this corner has the parts on one side and the cube on the other
        let low = 0, high = HALF_PI; // how steep such a line, falling to the right, can be
        for (const q of p) {
          const d = distance - near * (q[2] - z), s = (q[0] - x) / d - u, t = (q[1] - y) / d - v;
          if (s > 0) low = Math.max(low, t > 0 ? Infinity : Math.atan2(s, -t));
          else if (t > 0) high = Math.min(high, Math.atan2(-s, t));
        }
        return low > high;
      };
      if (u > 0 && up > 0 && under(distance)) {
        let from = distance, to = distance * 1.5;
        for (let i = 0; i < 12; i++) {
          const middle = (from + to) / 2;
          centre(middle);
          if (under(middle)) from = middle; else to = middle;
        }
        distance = to;
        centre(distance);
      }
    }
    const more = further(distance);
    if (more > distance) { distance = more; for (let i = 0; i < 4; i++) centre(distance); }
    const focus = new V3().addScaledVector(right, x).addScaledVector(up, y).addScaledVector(toEye, z);
    [this.azimuth, this.elevation] = now;
    this._basis();
    return { focus, distance: Math.max(distance, 1e-3) };
  }

  /** Take a view, as `view` gives it, for one picture: a movement that runs goes on afterwards. */
  place({ focus, distance, azimuth, elevation }) {
    this.focus.copy(focus);
    Object.assign(this, { distance, azimuth, elevation });
    this.update();
  }

  /** Move the view, in 350 ms or at once. */
  go(to, animate) {
    this.zoom = null;
    const from = this.view;
    to = { ...from, ...to };
    const turn = to.azimuth - from.azimuth;
    from.azimuth = to.azimuth - (turn - Math.round(turn / (2 * Math.PI)) * 2 * Math.PI); // the short way round
    this.tween = { from, to, start: null, ms: animate && !this.owner.still ? 350 : 0 };
    if (!this.tween.ms) this.step(0);
    this.owner.changed();
  }

  /** Advance a running movement. Returns true while it needs more frames. */
  step(now) {
    if (this.tween) {
      const { from, to, ms } = this.tween;
      this.tween.start ??= now;
      const t = ms ? Math.min(1, (now - this.tween.start) / ms) : 1;
      const e = t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2;
      this.focus.lerpVectors(from.focus, to.focus, e);
      this.distance = from.distance * (to.distance / from.distance) ** e;
      this.azimuth = from.azimuth + (to.azimuth - from.azimuth) * e;
      this.elevation = from.elevation + (to.elevation - from.elevation) * e;
      if (t === 1) this.tween = null;
      this.update();
      return !!this.tween;
    }
    if (this.zoom) {
      const { point, left } = this.zoom;
      const part = this.owner.still || Math.abs(left) < 0.004 ? left : left * 0.32;
      this.zoom.left -= part;
      this._scale(point, Math.exp(part));
      if (!this.zoom.left) this.zoom = null;
      return !!this.zoom;
    }
    return false;
  }

  _scale(point, factor) {
    const size = this.owner.sphere().radius;
    const distance = Math.min(Math.max(this.distance * factor, size * 1e-3), size * 40);
    this.focus.sub(point).multiplyScalar(distance / this.distance).add(point);
    this.distance = distance;
    this.update();
  }

  /** Turn the view about a point by mouse movement in pixels. */
  orbit(point, dx, dy) {
    const v = this.focus.clone().sub(point);
    const x = v.dot(this.right), y = v.dot(this.up), z = v.dot(this.toEye);
    const speed = 1.35 * Math.PI / Math.max(this.height, 300);
    this.azimuth -= dx * speed;
    this.elevation = Math.min(HALF_PI, Math.max(-HALF_PI, this.elevation + dy * speed));
    this._basis();
    this.focus.copy(point).addScaledVector(this.right, x).addScaledVector(this.up, y).addScaledVector(this.toEye, z);
    this.update();
    this.owner.changed();
  }

  /** The point of the scene under the cursor; next to the parts, the one at the depth of the focus. */
  pointAt(x, y) {
    return this.owner.pick(x, y) ?? this._onPlane(x, y);
  }

  _onPlane(x, y) {
    const box = this.element.getBoundingClientRect();
    const u = ((x - box.left) / box.width) * 2 - 1, v = 1 - ((y - box.top) / box.height) * 2;
    return this.focus.clone().addScaledVector(this.right, u * this.distance * TAN * this.aspect).addScaledVector(this.up, v * this.distance * TAN);
  }

  /** Move the view so that this point of the scene follows the cursor by so many pixels. */
  pan(point, dx, dy) {
    const size = this.pixelAt(point);
    this.focus.addScaledVector(this.right, -dx * size).addScaledVector(this.up, dy * size);
    this.update();
    this.owner.changed();
  }

  /** What a drag that begins here holds on to; beside the parts the model turns about its own centre. */
  _held(x, y, pan) {
    return this.owner.pick(x, y) ?? (pan ? this._onPlane(x, y) : this.owner.sphere().center.clone());
  }

  /** Whether two fingers on a touch pad made this event, and not a wheel; what began a movement stays it. */
  _isPad(e) {
    const now = e.timeStamp, goesOn = this.scroll && now - this.scroll.at < 250;
    // A wheel moves along one axis in steps, 120 for a notch or an eighth of it. A browser on a Mac gives three times the pixels of a touch pad.
    const [dx, dy, wx, wy] = [e.deltaX, e.deltaY, e.wheelDeltaX ?? 0, e.wheelDeltaY ?? 0], steps = dx ? wx : wy;
    const pad = goesOn ? this.scroll.pad : e.deltaMode === 0 && ((dx !== 0 && dy !== 0) || steps === -3 * (dx || dy) || steps % 15 !== 0);
    this.scroll = { at: now, pad };
    return pad;
  }

  _bind() {
    const el = this.element, fingers = new Map();
    let drag = null, pinch = null, middle = -Infinity; // middle: when that button was last pressed and let go
    const middleOf = () => { const [a, b] = [...fingers.values()]; return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, apart: Math.max(20, Math.hypot(a.x - b.x, a.y - b.y)) }; };
    const end = () => { drag = pinch = this.pivot = null; delete el.dataset.drag; this.owner.changed(); };
    const begin = (e, moved) => { drag = { id: e.pointerId, button: e.button, x: e.clientX, y: e.clientY, pan: e.button === 2 || (e.button === 1 ? !e.shiftKey : e.shiftKey), moved }; };
    this._listeners = {
      pointerdown: (e) => {
        if (e.pointerType === 'touch') {
          fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
          if (fingers.size === 2) { // the second finger turns an orbit into a pan
            end();
            pinch = middleOf();
            pinch.point = this._held(pinch.x, pinch.y, true);
            el.dataset.drag = 'pan';
          }
        }
        if (fingers.size > 1 ? false : drag || e.button > 2) return;
        this.tween = this.zoom = null;
        if (!pinch) begin(e, false);
        el.setPointerCapture(e.pointerId);
        el.focus({ preventScroll: true });
        e.preventDefault();
      },
      pointermove: (e) => {
        if (fingers.has(e.pointerId)) fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
        if (pinch) {
          if (fingers.size !== 2) return;
          const now = middleOf();
          this.pan(pinch.point, now.x - pinch.x, now.y - pinch.y);
          this._scale(pinch.point, pinch.apart / now.apart);
          Object.assign(pinch, now);
          this.owner.changed();
          return;
        }
        if (!drag || e.pointerId !== drag.id) return;
        const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
        if (!drag.moved) {
          if (Math.hypot(dx, dy) < 4) return;
          drag.moved = true;
          drag.point = this._held(drag.x, drag.y, drag.pan);
          this.pivot = drag.pan ? null : drag.point;
          el.dataset.drag = drag.pan ? 'pan' : 'orbit';
        }
        drag.x = e.clientX;
        drag.y = e.clientY;
        if (drag.pan) this.pan(drag.point, dx, dy); else this.orbit(drag.point, dx, dy);
      },
      pointerup: (e) => {
        fingers.delete(e.pointerId);
        if (pinch) { if (!fingers.size) end(); return; } // a finger that stays does not turn the model
        if (!drag || e.pointerId !== drag.id) return;
        const { moved, button } = drag;
        end();
        if (moved) return;
        if (button === 0) this.owner.click(e);
        if (button !== 1) return;
        const again = e.timeStamp - middle < 400;
        middle = again ? -Infinity : e.timeStamp;
        if (again) this.owner.fit();
      },
      pointercancel: (e) => { fingers.delete(e.pointerId); if (!pinch || !fingers.size) end(); },
      wheel: (e) => {
        e.preventDefault();
        if (!e.ctrlKey && this._isPad(e)) {
          this.tween = this.zoom = null;
          const same = this.swipe && e.timeStamp - this.swipe.at < 250 && this.swipe.turn === e.shiftKey;
          this.swipe = { at: e.timeStamp, turn: e.shiftKey, point: same ? this.swipe.point : this._held(e.clientX, e.clientY, !e.shiftKey) };
          if (e.shiftKey) this.orbit(this.swipe.point, -e.deltaX, -e.deltaY); else this.pan(this.swipe.point, -e.deltaX, -e.deltaY);
          return;
        }
        const lines = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaMode === 2 ? e.deltaY * 400 : e.deltaY;
        const by = Math.min(0.6, Math.max(-0.6, lines * (e.ctrlKey ? 0.01 : 0.0016)));
        // One turn of the wheel keeps the point it started on, also while the picture moves.
        const same = this.zoom && Math.hypot(e.clientX - this.zoom.x, e.clientY - this.zoom.y) < 3;
        this.zoom = { x: e.clientX, y: e.clientY, point: same ? this.zoom.point : this.pointAt(e.clientX, e.clientY), left: (this.zoom?.left ?? 0) + by };
        this.tween = null;
        this.owner.changed();
      },
      contextmenu: (e) => e.preventDefault(),
    };
    for (const [name, fn] of Object.entries(this._listeners)) el.addEventListener(name, fn, { passive: false });
  }

  dispose() {
    for (const [name, fn] of Object.entries(this._listeners)) this.element.removeEventListener(name, fn);
  }
}
