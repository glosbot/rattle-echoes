// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The page around the film: play, stop, jump, turn and come closer.

(async () => {
  const $ = (id) => document.getElementById(id), root = document.documentElement;
  try {
    document.title = ABOUT.title;
    const it = await film();
    window.film = it;
    if (new URLSearchParams(location.search).has('render')) { root.dataset.ready = 'yes'; return; }
    let t = Number(new URLSearchParams(location.search).get('t')) || 0, playing = !matchMedia('(prefers-reduced-motion: reduce)').matches && !new URLSearchParams(location.search).has('t'), before = performance.now(), fresh = true, scale = 1, slow = 0;
    const fit = () => {
      const ratio = Math.min(devicePixelRatio || 1, 2) * scale;
      it.size(Math.max(2, Math.round(innerWidth * ratio)), Math.max(2, Math.round(innerHeight * ratio))); fresh = true;
    };
    const state = () => { $('play').textContent = playing ? 'Pause' : t >= T.end ? 'Again' : 'Play'; };
    const play = (on) => { if (on && t >= T.end) t = 0; playing = on; before = performance.now(); state(); };
    fit(); addEventListener('resize', fit); state();
    $('time').max = T.end;
    $('time').addEventListener('input', () => { t = Number($('time').value); fresh = true; state(); });
    $('play').addEventListener('click', () => play(!playing));
    addEventListener('keydown', (e) => {
      if (e.target === $('time') && e.key.startsWith('Arrow')) return;
      if (e.key === 'Escape' && parent !== window) parent.postMessage({ film: 'end' }, '*'); // a page that shows the film may close it
      if (e.key === ' ' && e.target !== $('play')) { e.preventDefault(); play(!playing); }
      if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') { t = clamp(t + (e.key === 'ArrowRight' ? 1 : -1), 0, T.end); fresh = true; state(); }
    });
    // Turn with one finger, come closer with two or the wheel; twice brings the film's own view back
    const fingers = new Map(), stage = $('words');
    let apart = 0, tapped = 0;
    const gap = () => { const [a, b] = [...fingers.values()]; return Math.hypot(a.x - b.x, a.y - b.y); };
    stage.addEventListener('pointerdown', (e) => {
      stage.setPointerCapture(e.pointerId); fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (fingers.size === 2) apart = gap();
      if (e.timeStamp - tapped < 300) { Object.assign(it.turned, { yaw: 0, pitch: 0, zoom: 1 }); fresh = true; }
      tapped = e.timeStamp;
    });
    stage.addEventListener('pointermove', (e) => {
      const old = fingers.get(e.pointerId);
      if (!old) return;
      fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (fingers.size === 1) { it.turned.yaw -= (e.clientX - old.x) * 0.3; it.turned.pitch = clamp(it.turned.pitch + (e.clientY - old.y) * 0.25, -94, 90); }
      else if (fingers.size === 2) { const now = gap(); it.turned.zoom = clamp(it.turned.zoom * apart / now, 0.2, 3); apart = now; }
      fresh = true;
    });
    for (const name of ['pointerup', 'pointercancel']) stage.addEventListener(name, (e) => fingers.delete(e.pointerId));
    stage.addEventListener('wheel', (e) => { e.preventDefault(); it.turned.zoom = clamp(it.turned.zoom * Math.exp(e.deltaY * 0.001), 0.2, 3); fresh = true; }, { passive: false });
    const tick = (now) => {
      const passed = now - before; before = now;
      if (playing) {
        t = Math.min(t + Math.min(passed, 100) / 1000, T.end); fresh = true;
        if (t >= T.end) { playing = false; state(); }
        // A slow computer gets fewer pixels, not fewer pictures
        slow = passed > 40 ? slow + 1 : Math.max(0, slow - 0.5);
        if (slow > 25 && scale > 0.5) { scale *= 0.8; slow = 0; fit(); }
      }
      if (fresh) { fresh = false; it.show(t); $('time').value = t; $('clock').textContent = `${Math.floor(t)} / ${T.end} s`; }
      requestAnimationFrame(tick);
    };
    it.show(t); root.dataset.ready = 'yes'; $('wait').remove();
    const bar = $('bar');
    let idle;
    const wake = () => { bar.classList.remove('idle'); clearTimeout(idle); idle = setTimeout(() => bar.classList.add('idle'), 2000); };
    for (const event of ['pointermove', 'pointerdown', 'pointerup', 'pointercancel', 'wheel', 'keydown', 'focusin']) addEventListener(event, wake, { passive: true });
    wake();
    requestAnimationFrame((now) => { before = now; tick(now); });
  } catch (error) {
    $('wait').textContent = `The film cannot start: ${error.message}`; root.dataset.failed = 'yes';
    throw error;
  }
})();
