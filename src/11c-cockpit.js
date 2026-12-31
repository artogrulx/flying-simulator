// ===== Cockpit extras: notices, tower radio, checklists, the small map, replay and photo mode =====
const Notice = {
  queue: [], busy: false, xpSum: 0, xpT: 0,
  card(kind, head, title, text) { this.queue.push({ kind, head, title, text }); if (!this.busy) this.next(); },
  next() {
    const n = this.queue.shift(), el = $('notice'); if (!n) { this.busy = false; el.hidden = true; return; }
    this.busy = true; el.className = 'n-' + n.kind; el.innerHTML = `<i>${n.kind === 'rank' ? '✈' : '★'}</i><div><small>${esc(n.head)}</small><b>${esc(n.title)}</b><span>${esc(n.text)}</span></div>`; el.hidden = false;
    el.style.animation = 'none'; void el.offsetWidth; el.style.animation = ''; Sound.award(n.kind === 'rank');
    setTimeout(() => this.next(), 4200);
  },
  xp(n, why) { this.xpSum += n; const el = $('xpPop'); el.textContent = `+${this.xpSum} XP`; el.hidden = false; el.style.animation = 'none'; void el.offsetWidth; el.style.animation = ''; clearTimeout(this.xpT); this.xpT = setTimeout(() => { el.hidden = true; this.xpSum = 0; }, 2400); },
};

// ---- the tower: words at the bottom of the screen, and a voice if it is switched on ----
const Radio = (() => {
  const WORDS = ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine'];
  const digits = s => String(s).split('').map(c => /\d/.test(c) ? WORDS[+c] : { L: 'left', R: 'right', C: 'centre' }[c] || c).join(' ');
  let said = new Set(), hideAt = 0, airT = 0, lastTraffic = 0, wasGround = true;
  const call = () => Game.plane.def.name.split(' ')[0] + ' One';
  const wind = () => Env.windSpeed < 1 ? ['wind calm', 'wind calm'] : [`wind ${pad3(Env.windDir)}° at ${Math.round(Env.windSpeed * KT)} knots`, `wind ${digits(pad3(Env.windDir))} degrees, ${Math.round(Env.windSpeed * KT)} knots`];
  function say(who, text, spoken = text) {
    if (settings.radio === 'off') return;
    const el = $('radio'); el.innerHTML = `<b>${esc(who)}</b> ${esc(text)}`; el.hidden = false; hideAt = performance.now() + 3500 + text.length * 55; Sound.squelch();
    if (settings.voice === 'on' && 'speechSynthesis' in window && !Sound.muted) { try { const u = new SpeechSynthesisUtterance(spoken); u.lang = 'en-GB'; u.rate = 1.12; u.pitch = 0.9; u.volume = Math.min(1, settings.volume * 1.2); speechSynthesis.cancel(); speechSynthesis.speak(u); } catch { } }
  }
  const once = (key, fn) => { if (!said.has(key)) { said.add(key); fn(); } };
  function begin() {
    said = new Set(); airT = 0; lastTraffic = 0; wasGround = Game.plane.onGround; const w = wind(), id = Game.end.id, name = Game.ap.city || Game.ap.name;
    if (Game.setup.mission?.kind === 'glide') return setTimeout(() => Game.state === 'flying' && say(name + ' Tower', `${call()}, we see you. All runways are yours, ${w[0]}. Good luck.`, `${call()}, we see you. All runways are yours. ${w[1]}. Good luck.`), 1500);
    if (Game.mode === 'landing') setTimeout(() => Game.state === 'flying' && say(name + ' Tower', `${call()}, runway ${id}, ${w[0]}, cleared to land.`, `${call()}, runway ${digits(id)}, ${w[1]}, cleared to land.`), 1500);
    else if (Game.plane.onGround) setTimeout(() => Game.state === 'flying' && say(name + ' Tower', `${call()}, runway ${id}, ${w[0]}, cleared for take-off.`, `${call()}, runway ${digits(id)}, ${w[1]}, cleared for take off.`), 1500);
  }
  function update(dt) {
    if (hideAt && performance.now() > hideAt) { hideAt = 0; $('radio').hidden = true; }
    const p = Game.plane; if (!p || p.crashed || Game.mode === 'race' || Game.mode === 'rings') return;
    if (p.onGround) { if (!wasGround && p.d.gs < 1.5) { wasGround = true; const ap = p.d.runway && p.d.runway.rw.ap; if (ap && airT > 40) say(ap.city + ' Ground', `Welcome to ${ap.name}. Taxi to the stand when you are ready.`); airT = 0; said.delete('arr'); } return; }
    airT += dt; wasGround = false;
    if (airT > 14 && Game.startType === 'runway') once('dep', () => say('Departure', `${call()}, radar contact. Climb as you like and enjoy the flight.`));
    if (p.fail.engine) once('mayday', () => say('Emergency', `${call()}, understood, your engine has stopped. All other traffic is staying clear.`));
    if (airT > 100 && Game.mode === 'free' && p.d.agl < 1500 && p.d.vs < 0.5) {
      const near = Airports.near(p.d.lat, p.d.lon, 14000)[0];
      if (near && !said.has('arr' + near.ident)) { said.add('arr' + near.ident); let best = null; for (const e of Airports.ends(near)) { const k = Math.cos((e.hdg - Env.windDir) * DEG) * (Env.windSpeed > 1 ? 1 : 0) + e.rw.len / 4000; if (!best || k > best.k) best = { k, e }; } const w = wind(); say(near.city + ' Tower', `${call()}, ${near.ident} is ${fmtDist(Geo.dist(p.d.lat, p.d.lon, near.lat, near.lon))} away. Runway ${best.e.id} in use, ${w[0]}, cleared to land.`, `${call()}, runway ${digits(best.e.id)} in use, ${w[1]}, cleared to land.`); }
    }
    if ((lastTraffic -= dt) < 0) { lastTraffic = 2; for (const t of Life.traffic) if (t.kind !== 'high' && t.t > 0) { const v = TMPV.copy(t.P).sub(p.pos), dd = v.length(); if (dd < 4000 && dd > 150) { const rel = wrap360(Math.atan2(v.x, -v.z) * RAD - p.d.hdg), clock = Math.round(rel / 30) || 12; lastTraffic = 75; say('Departure', `${call()}, traffic at your ${clock} o'clock, ${fmtDist(dd)}, a ${t.name}, ${v.y > 60 ? 'above you' : v.y < -60 ? 'below you' : 'same height'}.`); break; } } }
  }
  return { begin, update, say };
})();

// ---- checklists that tick themselves ----
const Checklist = (() => {
  const LISTS = {
    start: ['Before take-off', p => [[!p.park, 'Parking brake off'], [p.flapIdx === p.def.takeoffFlaps || p.flapIdx > 0, 'Flaps ' + p.def.flapNames[p.def.takeoffFlaps]], [p.spoilerCmd === 0, 'Spoilers in'], [p.engineOn, 'Engine running'], [p.thr > 0.9, 'Full power'], [p.d.ias * KT > p.def.vr, `Pull at ${Math.round(p.def.vr)} kt`]]],
    climb: ['After take-off', p => [[p.d.vs > 0.5, 'Climbing'], ...(p.def.gearRetract ? [[p.gearCmd === 0, 'Gear up (G)']] : []), [p.flapIdx === 0, 'Flaps up'], [p.d.ias * KT > p.def.vy * 0.92, `Speed ${Math.round(p.def.vy)} kt or more`]]],
    cruise: ['Cruise', p => [[p.gearCmd === 0 || !p.def.gearRetract, 'Gear up'], [p.flapIdx === 0, 'Flaps up'], [p.thr < 0.92, 'Power back a little'], [Math.abs(p.d.vs) < 1.5, 'Level flight'], [AP.on, 'Autopilot (Z), if you like']]],
    approach: ['Before landing', p => [[p.d.ias * KT < p.def.vfe, `Below ${Math.round(p.def.vfe)} kt`], ...(p.def.gearRetract ? [[p.gear > 0.98, 'Gear down (G)']] : []), [p.flapIdx >= p.def.approachFlaps, 'Flaps ' + p.def.flapNames[p.def.approachFlaps]], [Math.abs(p.d.ias * KT - p.def.vapp) < 10, `Speed ${Math.round(p.def.vapp)} kt`], [p.d.vs > -6 && p.d.vs < -0.5, 'Sinking gently']]],
    roll: ['After landing', p => [[p.thr < 0.05, 'Power idle'], [p.brake > 0 || p.park || p.d.gs < 1.5, 'Brakes (B)'], [p.d.gs < 1.5, 'Stopped'], [p.flapIdx === 0, 'Flaps up']]],
  };
  let t = 0, flown = false, last = '';
  const phase = p => {
    if (p.onGround) return flown ? 'roll' : 'start';
    flown = true; const near = Airports.near(p.d.lat, p.d.lon, 15000).length > 0;
    if (Game.mode === 'landing' || (near && p.d.agl < 900 && p.d.vs < 0.3 && p.airTime > 40)) return 'approach';
    return p.d.agl < 1000 && p.airTime < 150 ? 'climb' : 'cruise';
  };
  return {
    begin() { flown = false; last = ''; $('check').hidden = settings.check !== 'on'; },
    toggle() { settings.check = settings.check === 'on' ? 'off' : 'on'; saveSettings(); $('check').hidden = settings.check !== 'on'; $('checkBtn').classList.toggle('on', settings.check === 'on'); last = ''; },
    update(dt) {
      if (settings.check !== 'on' || (t -= dt) > 0) return; t = 0.25; const p = Game.plane, [name, list] = LISTS[phase(p)];
      const html = `<b>${name}</b>` + list(p).map(([ok, s]) => `<span class="${ok ? 'ok' : ''}">${ok ? '✓' : '○'} ${esc(s)}</span>`).join('');
      if (html !== last) { last = html; $('check').innerHTML = html; }
    },
  };
})();

// ---- replay: the last five minutes, from any camera, at any speed ----
const Replay = (() => {
  const buf = []; let acc = 0, clock = 0, at = 0, rate = 1, playing = false, keep = null, on = false;
  const STEP = 0.05, MAX = 6000;
  function record(dt) {
    acc += dt; clock += dt; if (acc < STEP) return; acc = 0; const p = Game.plane, d = p.d;
    const q = Frame.toGeo(p.pos);
    buf.push([q.lat, q.lon, q.h, d.hdg, d.pitch, d.bank, p.flap, p.gear, p.spoiler, p.ctl.e, p.ctl.a, p.ctl.r, p.rpm, p.n1, p.onGround ? 1 : 0, p.smoke ? 1 : 0, p.thr, d.gs, d.ias, d.tas, d.vs, d.agl, clock]);
    if (buf.length > MAX) buf.splice(0, 600);
  }
  const T = 22, long = () => buf[buf.length - 1][T] - buf[0][T];
  function pose() {
    const p = Game.plane, t = at + buf[0][T]; let lo = 0, hi = buf.length - 1; while (hi - lo > 1) { const m = (lo + hi) >> 1; if (buf[m][T] <= t) lo = m; else hi = m; }
    const a = buf[lo], b = buf[hi], step = Math.max(0.001, b[T] - a[T]), f = clamp((t - a[T]) / step, 0, 1), L = n => lerp(a[n], b[n], f), A = n => a[n] + wrap180(b[n] - a[n]) * f;
    Frame.fromGeo(L(0), L(1), L(2), p.pos); p.setHeading(wrap360(A(3)), L(4), A(5));
    const nx = Frame.fromGeo(b[0], b[1], b[2], TMPV), pv = Frame.fromGeo(a[0], a[1], a[2], TMPL); p.vel.copy(nx).sub(pv).divideScalar(step);
    Object.assign(p, { flap: L(6), gear: L(7), spoiler: L(8), rpm: L(12), n1: L(13), onGround: !!a[14], smoke: !!a[15], thr: L(16) }); p.ctl.e = L(9); p.ctl.a = L(10); p.ctl.r = L(11);
    Object.assign(p.d, { lat: L(0), lon: L(1), alt: L(2), hdg: wrap360(A(3)), pitch: L(4), bank: A(5), gs: L(17), ias: L(18), tas: L(19), vs: L(20), agl: L(21) }); p.stallWarn = false; p.buffet = 0;
  }
  function open() {
    if (buf.length < 40) return toast('Fly a little first, then you can watch it again.');
    const p = Game.plane; if (!p) return;
    keep = { pos: p.pos.clone(), vel: p.vel.clone(), quat: p.quat.clone(), omega: p.omega.clone(), d: { ...p.d }, ctl: { ...p.ctl }, flap: p.flap, gear: p.gear, spoiler: p.spoiler, rpm: p.rpm, n1: p.n1, onGround: p.onGround, smoke: p.smoke, thr: p.thr, crashed: p.crashed, cam: Cam.mode };
    if (p.crashed) { p.crashed = null; p.root.visible = true; if (Game.fx) Game.fx.group.visible = false; }
    on = true; at = Math.max(0, long() - 60); rate = 1; playing = true; $('rpSpeed').value = '1'; $('rpSeek').max = long(); Input.looking = true; Cam.set(2); openOverlay('replay'); Career.unlock('ENCORE');
  }
  function close() {
    if (!on) return; on = false; Input.looking = false; const p = Game.plane; if (!p || !keep) return;
    p.pos.copy(keep.pos); p.vel.copy(keep.vel); p.quat.copy(keep.quat); p.omega.copy(keep.omega); Object.assign(p.d, keep.d); Object.assign(p.ctl, keep.ctl);
    for (const k of ['flap', 'gear', 'spoiler', 'rpm', 'n1', 'onGround', 'smoke', 'thr', 'crashed']) p[k] = keep[k];
    p._lastHdg = null; if (p.crashed) { p.root.visible = false; if (Game.fx) Game.fx.group.visible = true; } PlaneFX.clear(); Cam.set(keep.cam); keep = null;
  }
  function update(dt) {
    if (!on) return; const end = long();
    if (playing) { at += dt * rate; if (at >= end) { at = end; playing = false; } }
    pose(); $('rpPlay').textContent = playing ? '❚❚' : '▶'; if (document.activeElement !== $('rpSeek') || playing) $('rpSeek').value = at; $('rpTime').textContent = `${fmtTime(at).slice(0, -3)} / ${fmtTime(end).slice(0, -3)}`;
  }
  Events.on('rebase', xf => { if (keep) { xf.point(keep.pos); xf.dir(keep.vel); xf.quat(keep.quat); } });
  $('rpPlay').onclick = () => { if (!playing && at >= long() - 0.05) at = 0; playing = !playing; };
  $('rpSeek').addEventListener('input', () => { at = +$('rpSeek').value; playing = false; });
  $('rpSpeed').onchange = () => { rate = +$('rpSpeed').value; };
  $('rpView').onclick = () => Cam.set(Cam.mode + 1);
  $('rpExit').onclick = () => backOverlay();
  return { record, open, close, update, clear() { buf.length = 0; acc = 0; }, get on() { return on; }, get length() { return buf.length; } };
})();

// ---- photo mode: stop the world, move the camera, choose a look, save the picture ----
const Photo = (() => {
  const LOOKS = { none: '', warm: 'sepia(.25) saturate(1.25) contrast(1.05)', cool: 'hue-rotate(-12deg) saturate(1.1) brightness(1.03)', vivid: 'saturate(1.6) contrast(1.12)', mono: 'grayscale(1) contrast(1.15)', old: 'sepia(.75) contrast(.95) brightness(1.05)', drama: 'contrast(1.4) saturate(.8) brightness(.95)' };
  let on = false, st = null, time0 = 0;
  const val = id => +$(id).value;
  function open() {
    if (!Game.plane) return; const p = Game.plane; on = true; time0 = Env.time; Input.looking = true;
    st = { yaw: wrap180(p.d.hdg + 215), pitch: 8, dist: p.def.len * 2.1 + 6, x: 0, y: 0 }; $('phFov').value = 45; $('phRoll').value = 0; $('phTime').value = Env.time; $('phLook').value = 'none'; canvas.style.filter = ''; openOverlay('photo');
  }
  function close() { if (!on) return; on = false; Input.looking = false; canvas.style.filter = ''; Env.time = time0; Cam.init = false; }
  function camera_() {
    const p = Game.plane, L = Input.look; st.yaw = wrap180(st.yaw - L.dx * 0.25); st.pitch = clamp(st.pitch + L.dy * 0.2, -60, 89); st.dist = clamp(st.dist * Math.pow(1.02, L.zoom), p.def.len * 0.7, p.def.len * 60); L.dx = L.dy = L.zoom = 0; L.reset = false;
    p.parts.cockpit(false); const y = st.yaw * DEG, q = st.pitch * DEG;
    camera.position.set(Math.sin(y) * Math.cos(q), Math.sin(q), Math.cos(y) * Math.cos(q)).multiplyScalar(st.dist).add(p.pos);
    const g = Frame.toGeo(camera.position), gh = Terrain.heightAt(g.lat, g.lon).h; if (g.h < gh + 0.7) camera.position.y += gh + 0.7 - g.h;
    camera.up.set(0, 1, 0); camera.lookAt(p.pos); camera.rotateZ(val('phRoll') * DEG);
    const right = TMPR.set(1, 0, 0).applyQuaternion(camera.quaternion), k = st.dist * Math.tan(val('phFov') * DEG / 2);
    camera.position.addScaledVector(right, -val('phX') * k * 1.4).addScaledVector(TMPV.set(0, 1, 0).applyQuaternion(camera.quaternion), -val('phY') * k * 0.8);
    if (camera.fov !== val('phFov')) { camera.fov = val('phFov'); camera.updateProjectionMatrix(); }
    Env.time = val('phTime');
  }
  function save() {
    renderer.render(scene, camera); const w = canvas.width, h = canvas.height, c = document.createElement('canvas'); c.width = w; c.height = h; const g = c.getContext('2d');
    g.filter = LOOKS[$('phLook').value] || 'none'; g.drawImage(canvas, 0, 0); g.filter = 'none';
    const v = g.createRadialGradient(w / 2, h / 2, h * 0.45, w / 2, h / 2, Math.hypot(w, h) * 0.55); v.addColorStop(0, 'rgba(0,0,0,0)'); v.addColorStop(1, 'rgba(0,0,0,.38)'); g.fillStyle = v; g.fillRect(0, 0, w, h);
    c.toBlob(b => { if (!b) return; const a = document.createElement('a'); a.href = URL.createObjectURL(b); a.download = `flying-simulator-${Game.ap.ident}-${new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-')}.png`; document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 20000); }, 'image/png');
    $('photo').classList.remove('flash'); void $('photo').offsetWidth; $('photo').classList.add('flash'); Sound.shutter(); Career.unlock('PHOTOGRAPHER'); return c;
  }
  $('phLook').onchange = () => { canvas.style.filter = LOOKS[$('phLook').value]; };
  $('phSave').onclick = save; $('phExit').onclick = () => backOverlay();
  return { open, close, camera: camera_, save, get on() { return on; } };
})();
