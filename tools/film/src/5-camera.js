// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The way of the camera from key to key.

/** Smooth curves through the keys that never swing past a key. */
function track(keys) {
  const read = (key) => [...key.at, Math.log(key.w), Math.log(key.h), key.yaw, key.pitch], values = keys.map(read), slopes = values.map((_, i) => values[0].map((__, a) => {
    if (!i || i === keys.length - 1) return 0;
    const before = (values[i][a] - values[i - 1][a]) / (keys[i].t - keys[i - 1].t), after = (values[i + 1][a] - values[i][a]) / (keys[i + 1].t - keys[i].t);
    return before * after <= 0 ? 0 : 2 * before * after / (before + after);
  }));
  return (t) => {
    let i = 0;
    while (i < keys.length - 2 && t > keys[i + 1].t) i++;
    const d = keys[i + 1].t - keys[i].t, k = clamp((t - keys[i].t) / d), k2 = k * k, k3 = k2 * k;
    const v = values[i].map((a, n) => a * (2 * k3 - 3 * k2 + 1) + slopes[i][n] * d * (k3 - 2 * k2 + k) + values[i + 1][n] * (3 * k2 - 2 * k3) + slopes[i + 1][n] * d * (k3 - k2));
    return { at: v.slice(0, 3), w: Math.exp(v[3]), h: Math.exp(v[4]), yaw: v[5], pitch: v[6] };
  };
}

/** Put the camera of the scene where the view says. `room` is the part of the height that the words leave free; `shift` and `side` move the eye up and to the right. */
function aim(camera, { at, w, h, yaw, pitch }, room = 1, shift = 0, side = 0) {
  const half = Math.tan(camera.fov * Math.PI / 360), far = Math.max(h / 2 / half / room, w / 2 / half / camera.aspect);
  const a = yaw * Math.PI / 180, b = pitch * Math.PI / 180, V = THREE.Vector3;
  const back = new V(Math.cos(b) * Math.cos(a), Math.cos(b) * Math.sin(a), Math.sin(b)), right = new V(-Math.sin(a), Math.cos(a), 0), up = new V().crossVectors(back, right);
  const eye = new V(...at).addScaledVector(back, far).addScaledVector(up, shift * far * half).addScaledVector(right, side * far * half * camera.aspect);
  camera.near = SITE.land ? far * 0.1 : Math.max(0.3, far - 40); camera.far = far + (SITE.land ? 3000 : 60);
  camera.matrix.makeBasis(right, up, back).setPosition(eye);
  camera.updateMatrixWorld(true); camera.updateProjectionMatrix();
}
