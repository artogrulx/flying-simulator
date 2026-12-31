// ===== Menus, flight setup, world map, settings and the main loop =====
const OVERLAYS = ['loading', 'menu', 'setup', 'pause', 'settings', 'help', 'mapview', 'result', 'career', 'replay', 'photo'];
const stack = [];
const topOverlay = () => stack[stack.length - 1];
function syncOverlays() {
  const top = topOverlay(), flying = Game.state === 'flying';
  for (const id of OVERLAYS) $(id).hidden = id !== top;
  if (top !== 'replay') Replay.close(); if (top !== 'photo') Photo.close();
  $('hud').hidden = !flying || top === 'replay' || top === 'photo';
  Game.paused = flying && !!top;
  Input.active = flying && !top;
  if (top === 'mapview') MapView.start(); else MapView.stop();
  if (top === 'settings') refreshSettings();
  if (top === 'menu') showPilot();
  unfocusPad();
  if (top && document.pointerLockElement) document.exitPointerLock?.();
}
function showOnly(id) { stack.length = 0; if (id) stack.push(id); syncOverlays(); }
function openOverlay(id) { if (topOverlay() !== id) stack.push(id); syncOverlays(); }
function closeOverlays() { stack.length = 0; syncOverlays(); }
function backOverlay() {
  const top = topOverlay();
  if (!top || top === 'loading' || top === 'menu') return;
  if (top === 'setup') return showOnly('menu');
  if (top === 'result' && (!Game.plane || Game.plane.crashed || $('resFly').hidden)) return;
  stack.pop(); syncOverlays();
}
function setLoad(text, frac) { $('loadText').textContent = text; $('loadBar').style.width = Math.round(clamp(frac, 0, 1) * 100) + '%'; }
function toast(msg, kind = '', ms = 3500) {
  const box = $('toasts');
  for (const el of box.children) if (el.textContent === msg) { clearTimeout(el._t); el._t = setTimeout(() => el.remove(), ms); return; }
  const el = document.createElement('div'); el.className = 'toast ' + kind; el.textContent = msg; box.append(el);
  while (box.children.length > 3) box.firstElementChild.remove();
  el._t = setTimeout(() => el.remove(), ms);
}
let bigTimer = 0;
function bigMsg(text, ms = 800) { const el = $('bigmsg'); el.textContent = text; el.hidden = false; el.style.animation = 'none'; void el.offsetWidth; el.style.animation = ''; clearTimeout(bigTimer); bigTimer = setTimeout(() => { el.hidden = true; }, ms); }
function showResult(title, html, opt = {}) {
  $('resTitle').textContent = title; $('resBody').innerHTML = html;
  $('result').querySelector('.sheet').className = 'sheet small ' + (opt.kind || (/^(Crash|Off the)/.test(title) ? 'bad' : 'good'));
  $('resRetry').hidden = !opt.retry; $('resFly').hidden = !opt.fly; $('resReplay').hidden = Replay.length < 60;
  resNextMission = opt.next || null; $('resNext').hidden = !opt.next; $('resRetry').classList.toggle('primary', !opt.next);
  if (opt.next) $('resNext').textContent = 'Next: ' + opt.next.title;
  openOverlay('result');
}
function openPause() {
  $('pTime').value = Env.time; $('pTimeVal').textContent = fmtClock(Env.time);
  $('pWx').value = Env.live ? 'live' : Env.weather; $('pWind').value = Env.windName;
  openOverlay('pause');
}
function toMenu() {
  if (Game.plane) { attract.lat = Game.plane.d.lat; attract.lon = Game.plane.d.lon; attract.ground = Game.plane.d.groundH; attract.set = 'here'; }
  Game.clear(); Game.state = 'menu'; AP.on = false; Terrain.loading = false;
  PadHID.light(0, 0, 60);
  showOnly('menu');
}

// ---------- actions from every input ----------
function padStart() {
  const top = topOverlay();
  const f = document.querySelector('.padfocus'); if (f) return f.tagName === 'SELECT' ? (f.selectedIndex = (f.selectedIndex + 1) % f.options.length, f.dispatchEvent(new Event('change'))) : f.click();
  if (top === 'menu') openSetup(setup.mode || 'free');
  else if (top === 'career') $('careerFly').click();
  else if (top === 'replay') $('rpPlay').click();
  else if (top === 'photo') $('phSave').click();
  else if (top === 'setup') $('setupGo').click();
  else if (top === 'pause') $('pResume').click();
  else if (top === 'result') (!$('resNext').hidden ? $('resNext') : !$('resRetry').hidden ? $('resRetry') : !$('resFly').hidden ? $('resFly') : $('resMenu')).click();
  else if (top === 'help' || top === 'settings' || top === 'mapview') backOverlay();
}
Input.onAction = (name, arg) => {
  const top = topOverlay();
  if (top) {
    if (name === 'pause' && top === 'pause') return closeOverlays();
    if (name === 'map' && top === 'mapview') return backOverlay();
    if (name === 'back') return backOverlay();
    if (name === 'padStart') return padStart();
    if (name === 'menuNav') return padMove(arg);
    if (name === 'replay' && top === 'replay' || name === 'photo' && top === 'photo') return backOverlay();
    return;
  }
  Game.action(name, arg);
};

// ---- moving through the menus with a controller: jumps to the nearest button in that direction ----
function unfocusPad() { for (const e of document.querySelectorAll('.padfocus')) e.classList.remove('padfocus'); }
function padMove([dx, dy]) {
  const box = $(topOverlay()), cur = box.querySelector('.padfocus'), list = [...box.querySelectorAll('button, select, input[type=range]')].filter(e => e.offsetParent && !e.disabled);
  if (!list.length) return;
  if (cur && cur.type === 'range' && dx) { cur.value = +cur.value + dx * Math.max(+cur.step || 1, (cur.max - cur.min) / 20); cur.dispatchEvent(new Event('input')); return; }
  let best = null, bd = 1e9; const c = cur && cur.getBoundingClientRect();
  if (!cur) best = list[0]; else for (const e of list) {
    if (e === cur) continue; const r = e.getBoundingClientRect(), x = (r.left + r.right - c.left - c.right) / 2, y = (r.top + r.bottom - c.top - c.bottom) / 2, along = x * dx + y * dy, side = Math.abs(x * dy) + Math.abs(y * dx);
    if (along > 6 && along + side * 2.2 < bd) { bd = along + side * 2.2; best = e; }
  }
  if (best) { unfocusPad(); best.classList.add('padfocus'); best.scrollIntoView({ block: 'nearest' }); Sound.click(); }
}

// ---------- main menu ----------
for (const b of document.querySelectorAll('#menu .mode')) b.addEventListener('click', () => { Sound.init(); openSetup(b.dataset.mode); });
$('mMissions').onclick = () => openCareer('missions');
$('mDaily').onclick = () => openCareer('daily');
$('mLog').onclick = $('pilot').onclick = () => openCareer('log');
$('mAwards').onclick = () => openCareer('awards');
$('mSettings').onclick = () => openOverlay('settings');
$('mHelp').onclick = () => openOverlay('help');
$('helpClose').onclick = backOverlay;

// ---------- career: missions, the daily challenge, logbook, achievements, statistics ----------
const PLANE_NAME = id => (PLANES.find(p => p.id === id) || PLANES[0]).name, WX_NAME = id => ([...$('wxSel').options].find(o => o.value === id) || { text: id }).text;
const starRow = n => `<span class="st3">${'★'.repeat(n)}<i>${'★'.repeat(3 - n)}</i></span>`;
const nextMission = () => CAREER.missions.find(m => !Career.S.stars[m.id]) || CAREER.missions[0];
function showPilot() {
  const r = Career.rank(), S = Career.S, d = Career.daily(), nm = nextMission(), ap = Airports.byIdent.get(d.airport);
  $('pilotBadge').textContent = r.i + 1; $('pilotRank').textContent = r.name; $('pilotBar').style.width = Math.round(r.frac * 100) + '%';
  $('pilotXp').textContent = r.next ? `${S.xp.toLocaleString()} XP · ${(r.next.xp - S.xp).toLocaleString()} more for ${r.next.name}` : `${S.xp.toLocaleString()} XP`;
  $('pilotStars').textContent = `${Career.totalStars()}/${CAREER.missions.length * 3}`; $('pilotAwards').textContent = `${Object.keys(S.awards).length}/${CAREER.awards.length}`;
  $('heroNext').textContent = Career.totalStars() ? `Next: ${nm.title}` : `${CAREER.missions.length} missions, from your first take-off to storms at night`;
  $('heroDay').textContent = new Date(d.key + 'T12:00:00Z').toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });
  $('heroDaily').textContent = Career.dailyDone(d.key) ? `Done today: ${'★'.repeat(Career.dailyDone(d.key))}` : `${KIND_NAMES[d.kind]} at ${ap ? ap.city || ap.name : d.airport}`;
}
let careerTab = 'missions', careerPick = null;
function openCareer(tab, pick) { careerTab = tab; careerPick = pick || (tab === 'daily' ? Career.daily() : nextMission()); openOverlay('career'); drawCareer(); $('career').scrollTop = 0; }
const GOAL_TEXT = m => ({
  climb: () => `Climb ${fmtAlt(m.goal / FT)} above the airport`, circuit: () => `Land back with ${m.goal} points or more`, land: () => `Land with ${m.goal} points or more`, route: () => `Land at ${m.dest} and stop`,
  rings: () => `All rings. Three stars under ${fmtTime(m.goal).slice(0, -3)}`, race: () => m.goal === 1 ? 'Win the race' : `Finish in the first ${m.goal}`, glide: () => 'Reach the runway without an engine', tour: () => `See ${m.points.length} sights: ${m.points.map(p => p.name).join(', ')}`, drop: () => `Deliver to ${m.points.length} places`,
}[m.kind]());
function briefHtml(m) {
  const ap = Airports.byIdent.get(m.airport), to = m.dest && Airports.byIdent.get(m.dest), stars = m.daily ? Career.dailyDone(m.key) : Career.S.stars[m.id] || 0;
  return `<div class="brief"><div><span class="tag">${KIND_NAMES[m.kind]}</span> ${starRow(stars)}<h3>${esc(m.title)}</h3><p>${esc(m.text || 'The same challenge for everybody in the world, for today only. A new one comes at midnight UTC.')}</p>
    <dl><dt>Goal</dt><dd>${esc(GOAL_TEXT(m))}</dd><dt>Plane</dt><dd>${esc(PLANE_NAME(m.plane))}</dd><dt>From</dt><dd>${apLine(ap)}</dd>${to ? `<dt>To</dt><dd>${apLine(to)} <small>· ${fmtDist(Geo.dist(ap.lat, ap.lon, to.lat, to.lon))}</small></dd>` : ''}<dt>Weather</dt><dd>${WX_NAME(m.weather)}, ${m.wind} wind, ${fmtClock(m.time)}</dd><dt>Reward</dt><dd>${m.xp} XP</dd></dl></div><canvas id="briefMap"></canvas></div>`;
}
function drawCareer() {
  const S = Career.S, body = $('careerBody'); let h = '';
  for (const b of $('careerTabs').children) b.classList.toggle('sel', b.dataset.tab === careerTab);
  if (careerTab === 'missions') {
    h = briefHtml(careerPick);
    for (const c of CAREER.chapters) { const list = CAREER.missions.filter(m => m.chapter === c.n), got = list.reduce((t, m) => t + (S.stars[m.id] || 0), 0); h += `<div class="chapter"><b>${c.n}. ${esc(c.name)}</b><small>${esc(c.text)} · ${got}/${list.length * 3} ★</small></div><div class="missions">` + list.map(m => `<button class="mis${S.stars[m.id] ? ' done' : ''}${m === careerPick ? ' sel' : ''}" data-id="${m.id}">${starRow(S.stars[m.id] || 0)}<span class="tag">${KIND_NAMES[m.kind]}</span><b>${esc(m.title)}</b><small>${esc(PLANE_NAME(m.plane))} · ${m.airport}${m.dest ? ' → ' + m.dest : ''}</small></button>`).join('') + '</div>'; }
  } else if (careerTab === 'daily') {
    const days = [...Array(7)].map((_, i) => { const d = new Date(Date.now() - (6 - i) * 864e5), k = d.toISOString().slice(0, 10); return { k, n: Career.dailyDone(k), name: d.toLocaleDateString(undefined, { weekday: 'short', timeZone: 'UTC' }) }; });
    h = briefHtml(careerPick) + `<h3>This week</h3><div class="tiles">${days.map(d => `<div class="tile"><small>${esc(d.name)}</small><b>${d.n ? starRow(d.n) : '–'}</b></div>`).join('')}</div>`;
  } else if (careerTab === 'log') {
    h = S.log.length ? `<div class="scroller"><table class="logt"><tr><th>Date</th><th>Plane</th><th>Flight</th><th>Time</th><th>Distance</th><th>Touchdown</th><th>Points</th></tr>${S.log.map(l => `<tr><td>${esc(l.d)}</td><td>${esc(PLANE_NAME(l.p))}</td><td>${esc(l.f)} → ${l.x ? 'crashed' : l.t ? esc(l.t) : l.v != null ? 'off the airport' : 'left in the air'}</td><td>${Math.max(1, Math.round(l.s / 60))} min</td><td>${fmtDist(l.m)}</td><td>${l.v != null ? l.v + ' ft/min' : ''}</td><td>${l.g != null ? l.g : ''}</td></tr>`).join('')}</table></div>` : '<p>Your logbook is empty. Every flight you make is written here.</p>';
  } else if (careerTab === 'awards') {
    h = `<p>${Object.keys(S.awards).length} of ${CAREER.awards.length} earned. Each one gives 25 XP.</p><div class="awards">${CAREER.awards.map(a => `<div class="award${S.awards[a.id] ? ' has' : ''}"><i>${S.awards[a.id] ? '★' : '🔒'}</i><div><b>${esc(a.title)}</b><small>${esc(a.text)}${S.awards[a.id] ? ' · ' + S.awards[a.id] : ''}</small></div></div>`).join('')}</div>`;
  } else {
    const t = S.stats, r = Career.rank(), tile = (v, n) => `<div class="tile"><b>${v}</b><small>${n}</small></div>`, by = PLANES.map(p => [p.name, S.log.filter(l => l.p === p.id).length]);
    h = `<div class="tiles">${tile((t.seconds / 3600).toFixed(1) + ' h', 'in the air')}${tile(t.flights, 'flights')}${tile(t.landings, 'landings')}${tile(fmtDist(t.metres), 'flown')}${tile(t.best + ' / 100', 'best landing')}${tile(t.soft ? t.soft + ' ft/min' : '–', 'softest touchdown')}${tile(S.airports.length, 'airports visited')}${tile(S.countries.length, 'countries visited')}${tile(t.wins, 'races won')}${tile(t.drops, 'crates dropped')}${tile(t.crashes, 'crashes')}${tile(Career.totalStars(), 'mission stars')}</div>
      <h3>Planes flown</h3><div class="tiles">${by.map(([n, c]) => tile(c, esc(n))).join('')}</div>
      <h3>Ranks</h3><div class="ranks">${CAREER.ranks.map((q, i) => `<span class="${i <= r.i ? 'on' : ''}">${esc(q.name)} · ${q.xp.toLocaleString()} XP</span>`).join('')}</div>
      <h3>Start again</h3><p class="fine">Clears your XP, stars, logbook and achievements on this device.</p><button id="careerReset">Clear my career</button>`;
  }
  body.innerHTML = h; $('careerFly').hidden = careerTab !== 'missions' && careerTab !== 'daily';
  const reset = $('careerReset'); if (reset) reset.onclick = () => { if (reset.dataset.sure) { Career.reset(); drawCareer(); } else { reset.dataset.sure = 1; reset.textContent = 'Press again to clear everything'; } };
  drawBrief(0);
}
function drawBrief(n) { // the satellite picture sharpens as its tiles arrive
  const cv = document.getElementById('briefMap'); if (!cv || topOverlay() !== 'career' || !careerPick) return;
  const ap = Airports.byIdent.get(careerPick.airport), to = careerPick.dest && Airports.byIdent.get(careerPick.dest), far = to ? Geo.dist(ap.lat, ap.lon, to.lat, to.lon) : 0;
  MapView.onto(cv, to ? (ap.lat + to.lat) / 2 : ap.lat, to ? (ap.lon + to.lon) / 2 : ap.lon, to ? clamp(16.2 - Math.log2(far / 1000), 3, 11) : 12.6, true);
  if (n < 12) setTimeout(() => { if (document.getElementById('briefMap') === cv) drawBrief(n + 1); }, 350);
}
$('careerTabs').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; careerTab = b.dataset.tab; careerPick = careerTab === 'daily' ? Career.daily() : !careerPick || careerPick.daily ? nextMission() : careerPick; drawCareer(); });
$('careerBody').addEventListener('click', e => { const b = e.target.closest('.mis'); if (!b) return; careerPick = CAREER.missions.find(m => m.id === b.dataset.id); drawCareer(); $('career').scrollTo({ top: 0, behavior: 'smooth' }); });
$('careerBack').onclick = backOverlay;
$('careerFly').onclick = () => { if (careerPick) Mission.play(careerPick); };

// ---------- flight setup ----------
const MODE_TITLES = { free: 'Free flight', rings: 'Rings', landing: 'Landing challenge', race: 'Race' };
const MIN_RWY = { trainer: 350, aero: 350, bizjet: 1100, liner: 1800 };
const setup = Object.assign({ livery: {}, plane: 'trainer', airport: 'KSFO', runway: '', start: 'runway', dest: '', time: 13, weather: 'few', wind: 'light', mode: 'free' }, store.get('setup', {}));
const fmtLen = m => settings.units === 'metric' ? `${Math.round(m).toLocaleString()} m` : `${Math.round(m * FT).toLocaleString()} ft`;
const pad3 = n => String(Math.round(wrap360(n)) % 360).padStart(3, '0');
const apLine = ap => `<b>${ap.ident}</b> ${esc(ap.name)} <small>${esc(ap.city ? ap.city + ', ' : '')}${esc(ap.cc)}</small>`;

// ---- a live 3D preview of the chosen plane: drawn by the game's own renderer, then copied into a small canvas ----
const PlanePreview = (() => {
  const cv = $('planePrev'), g2 = cv.getContext('2d');
  const sc = new THREE.Scene(), cam = new THREE.PerspectiveCamera(28, 2, 0.1, 400);
  sc.add(new THREE.HemisphereLight(0xcfe4ff, 0x4a4036, 0.9));
  const sun = new THREE.DirectionalLight(0xfff1dc, 2.3); sun.position.set(-0.7, 0.9, 0.6); sc.add(sun);
  const bg = document.createElement('canvas'); bg.width = 4; bg.height = 256; { const g = bg.getContext('2d'), gr = g.createLinearGradient(0, 0, 0, 256); gr.addColorStop(0, '#24507d'); gr.addColorStop(1, '#9fc3e6'); g.fillStyle = gr; g.fillRect(0, 0, 4, 256); }
  const bgTex = new THREE.CanvasTexture(bg); bgTex.colorSpace = THREE.SRGBColorSpace; sc.background = bgTex;
  const blob = (() => { const c = document.createElement('canvas'); c.width = c.height = 128; const g = c.getContext('2d'), r = g.createRadialGradient(64, 64, 0, 64, 64, 64); r.addColorStop(0, 'rgba(0,0,0,.65)'); r.addColorStop(0.6, 'rgba(0,0,0,.3)'); r.addColorStop(1, 'rgba(0,0,0,0)'); g.fillStyle = r; g.fillRect(0, 0, 128, 128); return new THREE.CanvasTexture(c); })();
  const floor = new THREE.Group(), disc = new THREE.Mesh(new THREE.CircleGeometry(1, 64).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: 0x39434f })), rim = new THREE.Mesh(new THREE.RingGeometry(0.985, 1, 96).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: 0xffb84d }));
  const shade = new THREE.Mesh(new THREE.PlaneGeometry(1.3, 1.3).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ map: blob, transparent: true, depthWrite: false })); shade.position.y = 0.01; rim.position.y = 0.012;
  floor.add(disc, rim, shade); sc.add(floor);
  let key = '', cur = null, def = null, yaw = 2.5, pitch = 0.2, drag = null, idle = 0, size = 10;
  const dispose = () => { if (cur) { sc.remove(cur.root); PlaneModel.dispose(cur.root); cur = null; } };
  function show(id, idx) {
    const k = id + ':' + idx; if (k === key) return; key = k;
    dispose(); def = PLANES.find(p => p.id === id); if (!def) return;
    cur = PlaneModel.build(def, liveryOf(id, idx));
    cur.parts.cockpit(false); cur.root.position.y = -def.main[1] + 0.02; sc.add(cur.root);
    size = Math.max(def.model.len, def.model.span); floor.scale.setScalar(size * 0.72);
    PlaneModel.lights(cur.root, cur.parts, true, 0.03, true, true, false);
  }
  cv.addEventListener('pointerdown', e => { drag = { x: e.clientX, y: e.clientY }; cv.setPointerCapture(e.pointerId); });
  cv.addEventListener('pointermove', e => { if (!drag) return; yaw -= (e.clientX - drag.x) * 0.012; pitch = clamp(pitch + (e.clientY - drag.y) * 0.006, -0.1, 0.75); drag.x = e.clientX; drag.y = e.clientY; idle = 0; });
  const up = () => { drag = null; }; cv.addEventListener('pointerup', up); cv.addEventListener('pointercancel', up);
  const vp = new THREE.Vector4(), tgt = new THREE.Vector3();
  function draw(now, dt) {
    if (!cur) return;
    const pr = renderer.getPixelRatio(), w = Math.round(cv.clientWidth), h = Math.round(cv.clientHeight);
    if (w < 8 || h < 8) return;
    if (cv.width !== Math.round(w * pr) || cv.height !== Math.round(h * pr)) { cv.width = Math.round(w * pr); cv.height = Math.round(h * pr); }
    idle += dt; if (!drag && idle > 1.5) yaw += dt * 0.45;
    const m = def.model; PlaneModel.spin(cur.parts, 1100, dt); for (const f of cur.parts.fans || []) f.rotation.z += dt * 6;
    PlaneEnv.update(now); sc.environment = scene.environment;
    cam.aspect = w / h; cam.fov = 28; cam.updateProjectionMatrix();
    const tf = Math.tan(cam.fov * Math.PI / 360), r = Math.max(0.24 * size / (0.55 * tf), 0.5 * size / (0.65 * tf * cam.aspect)) + size * 0.05;
    tgt.set(0, m.rad * 0.5 + (m.fin || 0) * 0.3, m.len * 0.02);
    cam.position.set(tgt.x + Math.sin(yaw) * Math.cos(pitch) * r, tgt.y + Math.sin(pitch) * r + 0.2, tgt.z + Math.cos(yaw) * Math.cos(pitch) * r); cam.lookAt(tgt);
    renderer.getViewport(vp); const st = renderer.getScissorTest();
    renderer.setViewport(0, 0, w, h); renderer.setScissor(0, 0, w, h); renderer.setScissorTest(true);
    renderer.render(sc, cam);
    g2.drawImage(renderer.domElement, 0, renderer.domElement.height - h * pr, w * pr, h * pr, 0, 0, cv.width, cv.height);
    renderer.setViewport(vp); renderer.setScissorTest(st);
  }
  return { show, draw, dispose };
})();
function openSetup(mode) {
  setup.mode = mode;
  $('setupTitle').textContent = MODE_TITLES[mode];
  $('startWrap').hidden = mode !== 'free'; $('destSec').hidden = mode !== 'free';
  $('apSearch').value = ''; $('apResults').innerHTML = ''; $('destSearch').value = ''; $('destResults').innerHTML = '';
  renderPlanes(); chooseAirport(setup.airport); renderDest();
  $('startSel').value = setup.start; $('timeSel').value = setup.time; $('timeVal').textContent = fmtClock(setup.time);
  $('wxSel').value = setup.weather; $('windSel').value = setup.wind;
  showOnly('setup');
  $('setup').querySelector('.sheet').scrollTop = 0;
}
function renderPlanes() {
  $('planeCards').innerHTML = PLANES.map(p => `<button class="card${p.id === setup.plane ? ' sel' : ''}" data-id="${p.id}"><b>${esc(p.name)}</b><span>${esc(p.kind)}</span><small>${esc(p.desc)}</small></button>`).join('');
  const list = PLANE_LIVERIES[setup.plane] || [], cur = (setup.livery[setup.plane] | 0) % list.length;
  $('liveryRow').innerHTML = list.map((l, i) => `<button class="sw${i === cur ? ' sel' : ''}" data-i="${i}" title="${esc(l.name)}"><i style="background:linear-gradient(135deg,${l.colors[0]} 0 38%,${l.colors[1]} 38% 72%,${l.colors[2]} 72%)"></i>${esc(l.name)}</button>`).join('');
  PlanePreview.show(setup.plane, cur);
}
$('liveryRow').addEventListener('click', e => { const b = e.target.closest('.sw'); if (!b) return; setup.livery[setup.plane] = +b.dataset.i; renderPlanes(); });
$('planeCards').addEventListener('click', e => { const b = e.target.closest('.card'); if (!b) return; setup.plane = b.dataset.id; renderPlanes(); chooseAirport(setup.airport); });
function chooseAirport(ident) {
  const ap = Airports.byIdent.get(ident) || Airports.byIdent.get('KSFO') || Airports.list[0];
  setup.airport = ap.ident;
  const ends = Airports.ends(ap), longest = Math.max(...ap.runways.map(r => r.len));
  const short = longest < (MIN_RWY[setup.plane] || 0);
  $('apChosen').innerHTML = `${apLine(ap)}<br><small>Elevation ${fmtAlt(ap.elev)} · ${ap.runways.length} runway${ap.runways.length > 1 ? 's' : ''}</small>${short ? `<br><small class="warn">The runways here are short for this plane. Take-off may be hard.</small>` : ''}`;
  $('rwySel').innerHTML = ends.map(e => `<option value="${esc(e.id)}">${esc(e.id)} · ${fmtLen(e.rw.len)} · heading ${pad3(e.hdg)}°${e.rw.surface === 'G' ? ' · grass' : ''}</option>`).join('');
  if (!ends.some(e => e.id === setup.runway)) { let best = ends[0]; for (const e of ends) if (e.rw.len > best.rw.len + 1) best = e; setup.runway = best.id; }
  $('rwySel').value = setup.runway;
  renderDest();
}
function listResults(box, aps, fromAp) {
  box.innerHTML = aps.map(ap => `<button data-id="${ap.ident}">${apLine(ap)}${fromAp ? ` <small>· ${fmtDist(Geo.dist(fromAp.lat, fromAp.lon, ap.lat, ap.lon))}</small>` : ''}</button>`).join('') || (fromAp !== undefined ? '<small>No airport found. Try a city or a code.</small>' : '');
}
$('apSearch').addEventListener('input', () => { const q = $('apSearch').value; listResults($('apResults'), q.trim() ? Airports.search(q, 8) : []); if (q.trim() && !$('apResults').children.length) $('apResults').innerHTML = '<small>No airport found. Try a city or a code.</small>'; });
$('apResults').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; chooseAirport(b.dataset.id); $('apSearch').value = ''; $('apResults').innerHTML = ''; });
$('apFeatured').innerHTML = Airports.FEATURED.map(id => { const ap = Airports.byIdent.get(id); return `<button data-id="${id}" title="${esc(ap.name)}">${id} <small>${esc(ap.city || ap.name)}</small></button>`; }).join('');
$('apFeatured').addEventListener('click', e => { const b = e.target.closest('button'); if (b) chooseAirport(b.dataset.id); });
$('apRandom').onclick = () => {
  const need = MIN_RWY[setup.plane] || 0, pool = Airports.list.filter(a => a.runways.some(r => r.len >= need) && (a.large || Math.random() < 0.3));
  chooseAirport(pool[Math.floor(Math.random() * pool.length)].ident);
};
$('apMapBtn').onclick = () => MapView.open('pick');
$('rwySel').onchange = () => { setup.runway = $('rwySel').value; };
function renderDest() {
  const dest = setup.dest && Airports.byIdent.get(setup.dest), from = Airports.byIdent.get(setup.airport);
  if (!dest) { $('destChosen').innerHTML = '<small>No destination: fly anywhere you like.</small>'; return; }
  const dd = from ? Geo.dist(from.lat, from.lon, dest.lat, dest.lon) : 0, plane = PLANES.find(p => p.id === setup.plane);
  const hours = dd / (Math.min(plane.vcruise, plane.vno * 1.25) / KT) / 3600;
  $('destChosen').innerHTML = `→ ${apLine(dest)}<br><small>${fmtDist(dd)} · about ${hours < 1 ? Math.max(1, Math.round(hours * 60)) + ' min' : hours.toFixed(1) + ' h'} at cruise speed${hours > 1.5 ? '. Tip: raise the simulation speed in Settings.' : ''}</small>`;
}
$('destSearch').addEventListener('input', () => { const q = $('destSearch').value; listResults($('destResults'), q.trim() ? Airports.search(q, 8) : [], q.trim() ? Airports.byIdent.get(setup.airport) : undefined); });
$('destResults').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; setup.dest = b.dataset.id; $('destSearch').value = ''; $('destResults').innerHTML = ''; renderDest(); });
$('destClear').onclick = () => { setup.dest = ''; renderDest(); };
$('timeSel').addEventListener('input', () => { setup.time = +$('timeSel').value; $('timeVal').textContent = fmtClock(setup.time); });
$('setupBack').onclick = () => showOnly('menu');
$('setupGo').onclick = () => {
  setup.runway = $('rwySel').value; setup.start = $('startSel').value; setup.weather = $('wxSel').value; setup.wind = $('windSel').value;
  store.set('setup', setup);
  Sound.init();
  if (settings.tilt === 'on' && !Input.tilt.on) Input.setTilt(true);
  Game.start({ ...setup, dest: setup.mode === 'free' ? setup.dest : '' }).catch(err => { console.error(err); toMenu(); alert('Could not start the flight: ' + err.message); });
};
$('loadSkip').onclick = () => { if (Game.state === 'loading') Game.begin(); };

// ---------- pause ----------
$('pWx').innerHTML = $('wxSel').innerHTML; $('pWind').innerHTML = $('windSel').innerHTML;
$('pResume').onclick = closeOverlays;
$('pRestart').onclick = () => Game.restart();
$('pSettings').onclick = () => openOverlay('settings');
$('pHelp').onclick = () => openOverlay('help');
$('pMenu').onclick = toMenu;
$('pTime').addEventListener('input', () => { Env.time = +$('pTime').value; $('pTimeVal').textContent = fmtClock(Env.time); });
$('pWx').onchange = $('pWind').onchange = async () => {
  if ($('pWx').value !== 'live') return setWeather($('pWx').value, $('pWind').value);
  const p = Game.plane, w = p && await LiveWeather.get(p.d.lat, p.d.lon); if (!Game.plane || Game.plane !== p) return;
  if (!w) { $('pWx').value = Env.weather; return toast('The real weather could not be reached.', 'warn'); }
  setWeather(w.weather, w.wind); Env.windDir = w.dir; Env.windSpeed = w.speed; Env.live = w; $('pWind').value = w.wind; toast(`Real weather here: ${Math.round(w.temp)}°C, wind ${pad3(w.dir)}° ${Math.round(w.speed * KT)} kt`, 'good', 6000);
};
$('pReplay').onclick = () => { closeOverlays(); Replay.open(); };
$('pPhoto').onclick = () => { closeOverlays(); Photo.open(); };
$('pCheck').onclick = () => { closeOverlays(); Checklist.toggle(); };
$('pMap').onclick = () => { closeOverlays(); openMap('flight'); };

// ---------- result ----------
$('resRetry').onclick = () => Game.restart();
$('resFly').onclick = () => closeOverlays();
let resNextMission = null;
$('resNext').onclick = () => { if (resNextMission) Mission.play(resNextMission); };
$('resReplay').onclick = () => Replay.open();
$('resMenu').onclick = toMenu;

// ---------- settings ----------
function refreshSettings() {
  for (const el of document.querySelectorAll('[data-set]')) el.value = settings[el.dataset.set];
  $('padStatus').textContent = padText();
}
let padNames = '';
const padText = () => padNames ? 'Connected: ' + padNames + (PadHID.connected ? ' · ' + PadHID.message : '') : PadHID.connected ? PadHID.message : 'No controller yet. Plug one in or pair it, then press any button.';
for (const el of document.querySelectorAll('[data-set]')) {
  const k = el.dataset.set;
  el.addEventListener(el.type === 'range' ? 'input' : 'change', () => {
    settings[k] = el.type === 'range' ? +el.value : el.value; saveSettings();
    if (k === 'quality') { applyQuality(); dynScale = 1; }
    if (k === 'look') Terrain.relook();
    if (k === 'mapGround') OSM.restyle();
    if (k === 'real3d' || k === 'gkey') Real3D.restart();
    if (k === 'panel') Panel.relayout();
    if (k === 'check') $('check').hidden = settings.check !== 'on';
    if (k === 'life' && Game.state === 'flying') Life.begin();
    if (k === 'rate') $('speedBtn').textContent = settings.rate + '×';
    if (k === 'tilt') Input.setTilt(settings.tilt === 'on').then(on => { el.value = on ? 'on' : 'off'; if (settings.tilt === 'on' && !on) alert('Tilt steering is not available on this device.'); });
    if (k === 'units' && topOverlay() === 'setup') chooseAirport(setup.airport);
  });
}
$('setClose').onclick = backOverlay;
$('tiltCenter').onclick = () => { Input.center(); toast('Tilt centred'); };
$('hidConnect').onclick = async () => {
  if (!PadHID.supported) { $('padStatus').textContent = PadHID.message; return; }
  await PadHID.connect(); $('padStatus').textContent = padText();
  if (PadHID.connected) { PadHID.light(0, 120, 255); PadHID.rumble(200, 0.3, 0.6); }
};
Events.on('pads', names => {
  const had = padNames; padNames = names; if (topOverlay() === 'settings') $('padStatus').textContent = padText();
  if (names && names !== had && Game.state === 'flying') toast('Controller ready: ' + names + (settings.padLayout === 'bumpers' ? ' · R1 / L1 throttle' : ' · R2 / L2 throttle'), 'good', 5000);
});
Events.on('ap', (on, why) => {
  if (Game.state !== 'flying') return;
  if (on) $('apbar').classList.remove('closed');
  if (on) toast('Autopilot on' + (AP.navMode ? ': flying to ' + (Game.dest ? Game.dest.ident : 'the route') : ': holding heading and height'), 'good');
  else { Sound.apOff(); toast(why || 'Autopilot off', why ? 'warn' : ''); }
});
Events.on('view', name => { if (Game.state === 'flying') toast('View: ' + name); });
Events.on('terrainOffline', what => toast(what === 'heights' ? 'Could not load the real mountains. Using made-up hills.' : 'Could not load the satellite photos. Using the painted look.', 'warn', 6000));
$('muteBtn').classList.add('on');

// ---------- the world map ----------
const MapView = (() => {
  const cv = $('mapcanvas'), big = cv.getContext('2d'); let g = big, small = false;
  const EOX = 'https://tiles.maps.eox.at/wmts/1.0.0/';
  // Each layer: where its tiles come from and the deepest zoom it has. Labels (places, roads, borders) are a
  // see-through layer drawn over the photos.
  const LAYERS = {
    sat: { url: (z, x, y) => `${EOX}s2cloudless_3857/default/g/${z}/${y}/${x}.jpg`, max: 15 },
    map: { url: (z, x, y) => `${EOX}osm_3857/default/g/${z}/${y}/${x}.jpg`, max: 16 },
    labels: { url: (z, x, y) => `${EOX}overlay_bright_3857/default/g/${z}/${y}/${x}.png`, max: 14 },
  };
  const STYLES = [
    { id: 'hybrid', name: 'Satellite + labels', layers: ['sat', 'labels'], credit: 'Sentinel-2 cloudless by EOX (Copernicus Sentinel data 2016) · Labels © OpenStreetMap contributors, rendering EOX' },
    { id: 'map', name: 'Street map', layers: ['map'], credit: '© OpenStreetMap contributors, rendering EOX' },
    { id: 'sat', name: 'Satellite', layers: ['sat'], credit: 'Sentinel-2 cloudless by EOX (Copernicus Sentinel data 2016)' },
  ];
  const style = () => STYLES.find(t => t.id === settings.mapStyle) || STYLES[0];
  const cache = new Map();
  const trail = []; let trailPlane = null, trailAt = 0;
  let W = 0, H = 0, dpr = 1, cx = 128, cy = 128, z = 3, purpose = 'flight', sel = null, running = false, dirty = true, follow = true;
  const wx = lon => Tiles.x(lon, 0) * 256, wy = lat => Tiles.y(lat, 0) * 256;
  const sx = x => (x - cx) * 2 ** z + W / 2, sy = y => (y - cy) * 2 ** z + H / 2;
  const span = () => 256 * 2 ** z;
  // the copy of a point nearest the screen centre (the map repeats east and west)
  const px = lon => { let X = sx(wx(lon)); const S = span(); X = ((X - W / 2) % S + S * 1.5) % S - S / 2 + W / 2; return X; };
  const py = lat => sy(wy(lat));
  function img(layer, tz, x, y) {
    const key = layer + tz + '/' + x + '/' + y; let im = cache.get(key);
    if (!im) {
      im = new Image(); im.onload = () => { dirty = true; }; im.onerror = () => { im.failed = true; }; im.src = LAYERS[layer].url(tz, x, y);
      cache.set(key, im); if (cache.size > 900) cache.delete(cache.keys().next().value);
    } else { cache.delete(key); cache.set(key, im); }
    return im;
  }
  const ready = im => im && im.complete && im.naturalWidth > 0;
  function resize() { dpr = Math.min(devicePixelRatio || 1, 2); W = cv.clientWidth || innerWidth; H = cv.clientHeight || innerHeight; cv.width = W * dpr; cv.height = H * dpr; dirty = true; }
  function drawLayer(layer) {
    // sharper tiles on high-density screens; past a layer's deepest zoom its last tiles are enlarged
    const tz = clamp(Math.round(z + (dpr > 1 ? 0.45 : 0)), 1, LAYERS[layer].max), n = 1 << tz, size = 256 * 2 ** (z - tz);
    const x0 = Math.floor((cx - W / 2 / 2 ** z) / 256 * n), x1 = Math.floor((cx + W / 2 / 2 ** z) / 256 * n);
    const y0 = Math.max(0, Math.floor((cy - H / 2 / 2 ** z) / 256 * n)), y1 = Math.min(n - 1, Math.floor((cy + H / 2 / 2 ** z) / 256 * n));
    for (let ty = y0; ty <= y1; ty++) for (let tx = x0; tx <= x1; tx++) {
      const X = sx(tx / n * 256), Y = sy(ty / n * 256), xw = ((tx % n) + n) % n;
      const im = img(layer, tz, xw, ty);
      if (ready(im)) { g.drawImage(im, X, Y, size + 0.5, size + 0.5); continue; }
      for (let k = 1; k <= 5 && tz - k >= 1; k++) { // a coarser tile while this one loads
        const pz = tz - k, ppx = xw >> k, ppy = ty >> k, pi = cache.get(layer + pz + '/' + ppx + '/' + ppy);
        if (ready(pi)) { const f = 256 >> k; g.drawImage(pi, (xw - (ppx << k)) * f, (ty - (ppy << k)) * f, f, f, X, Y, size + 0.5, size + 0.5); break; }
      }
    }
  }
  const text = (t, X, Y, color = '#fff', font = '600 11px system-ui, sans-serif') => {
    g.font = font; g.lineWidth = 3; g.strokeStyle = 'rgba(0,0,0,.75)'; g.strokeText(t, X, Y); g.fillStyle = color; g.fillText(t, X, Y);
  };
  const visible = (X, Y, m = 30) => X > -m && X < W + m && Y > -m && Y < H + m;
  function runways() {
    const mpp = 40075016.7 * Math.cos(cy2lat() * DEG) / span(); // metres per screen pixel
    for (const ap of Airports.list) {
      const X = px(ap.lon), Y = py(ap.lat); if (!visible(X, Y, 400)) continue;
      for (const rw of ap.runways) {
        const X1 = X + (px(rw.lon1) - X), Y1 = py(rw.lat1), X2 = X + (px(rw.lon2) - X), Y2 = py(rw.lat2);
        g.lineCap = 'butt'; g.strokeStyle = 'rgba(30,32,36,.92)'; g.lineWidth = Math.max(3, rw.width / mpp);
        g.beginPath(); g.moveTo(X1, Y1); g.lineTo(X2, Y2); g.stroke();
        g.strokeStyle = 'rgba(255,255,255,.85)'; g.lineWidth = 1; g.setLineDash([6, 5]);
        g.beginPath(); g.moveTo(X1, Y1); g.lineTo(X2, Y2); g.stroke(); g.setLineDash([]);
        if (z >= 13) { // runway numbers at each end
          const ux = (X2 - X1), uy = (Y2 - Y1), l = Math.hypot(ux, uy) || 1, o = 14;
          g.textAlign = 'center'; text(rw.id1, X1 - ux / l * o, Y1 - uy / l * o, '#ffe9a8'); text(rw.id2, X2 + ux / l * o, Y2 + uy / l * o, '#ffe9a8'); g.textAlign = 'left';
        }
      }
    }
  }
  const cy2lat = () => Tiles.lat(cy / 256, 0);
  function scaleBar() {
    const mpp = 40075016.7 * Math.cos(cy2lat() * DEG) / span(), metric = settings.units === 'metric';
    const unit = metric ? 1000 : 1852, maxLen = Math.min(160, W * 0.3) * mpp / unit;
    const step = [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000].filter(v => v <= maxLen).pop() || 0.1;
    const len = step * unit / mpp, X = 14, Y = 26;
    g.fillStyle = 'rgba(8,16,28,.7)'; g.fillRect(X - 6, Y - 18, len + 12 + 60, 28);
    g.strokeStyle = '#fff'; g.lineWidth = 2; g.beginPath(); g.moveTo(X, Y - 5); g.lineTo(X, Y); g.lineTo(X + len, Y); g.lineTo(X + len, Y - 5); g.stroke();
    g.textBaseline = 'alphabetic'; text(`${step} ${metric ? 'km' : 'nm'}`, X + len + 8, Y + 1); g.textBaseline = 'middle';
  }
  function draw() {
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.fillStyle = '#0b1c30'; g.fillRect(0, 0, W, H);
    const st = style();
    if (!Terrain.status.imgOff) for (const layer of st.layers) drawLayer(layer);
    g.textBaseline = 'middle';
    if (z >= (small ? 9.5 : 10.5)) runways();
    // airports: the big ones first; every airport from zoom 6.5, with names when zoomed in
    const showAll = z >= 6.5, idents = z >= 8, names = z >= 9.5 && !small;
    for (const ap of Airports.list) {
      if (!ap.large && !showAll) continue;
      const X = px(ap.lon), Y = py(ap.lat); if (!visible(X, Y)) continue;
      g.fillStyle = ap.large ? '#ffd23f' : '#9fd3ff'; g.strokeStyle = 'rgba(0,0,0,.7)'; g.lineWidth = 1.5;
      g.beginPath(); g.arc(X, Y, ap.large ? 4 : 3, 0, 7); g.fill(); g.stroke();
      if (idents || (ap.large && z >= 5.5)) text(ap.ident, X + 7, Y, ap.large ? '#ffe9a8' : '#fff');
      if (names || (ap.large && z >= 7)) text(ap.name, X + 7, Y + 13, '#dfeaff', '500 10px system-ui, sans-serif');
    }
    // rings or race gates, numbered, the next one brighter
    const c = Game.state === 'flying' && Game.course;
    if (c && c.rings) {
      g.strokeStyle = 'rgba(255,184,77,.6)'; g.lineWidth = 1.5; g.beginPath();
      c.rings.forEach((r, i) => { const X = px(r.lon), Y = py(r.lat); i ? g.lineTo(X, Y) : g.moveTo(X, Y); }); g.stroke();
      c.rings.forEach((r, i) => {
        const X = px(r.lon), Y = py(r.lat), next = i === Game.ringIdx, done = i < Game.ringIdx;
        g.fillStyle = done ? 'rgba(120,120,120,.8)' : next ? '#ffb84d' : 'rgba(255,184,77,.55)';
        g.beginPath(); g.arc(X, Y, next ? 8 : 6, 0, 7); g.fill(); g.strokeStyle = '#000'; g.lineWidth = 1; g.stroke();
        g.textAlign = 'center'; text(String(i + 1), X, Y, next ? '#000' : '#fff', '700 9px system-ui, sans-serif'); g.textAlign = 'left';
      });
    }
    const p = Game.plane, flying = p && Game.state === 'flying';
    const dest = purpose === 'pick' ? null : Game.state === 'flying' ? Game.dest : setup.dest && Airports.byIdent.get(setup.dest);
    const from = flying ? { lat: p.d.lat, lon: p.d.lon } : Airports.byIdent.get(setup.airport);
    if (dest && from) { // route line along the great circle
      const dd = Geo.dist(from.lat, from.lon, dest.lat, dest.lon), b = Geo.bearing(from.lat, from.lon, dest.lat, dest.lon);
      g.strokeStyle = '#ff5ad1'; g.lineWidth = 2.5; g.setLineDash([8, 6]); g.beginPath();
      let lastX = null;
      for (let i = 0; i <= 64; i++) {
        const q = i ? Geo.dest(from.lat, from.lon, b, dd * i / 64) : from, X = sx(wx(q.lon)), Y = sy(wy(q.lat));
        if (lastX === null || Math.abs(X - lastX) > W) g.moveTo(X, Y); else g.lineTo(X, Y); lastX = X;
      }
      g.stroke(); g.setLineDash([]);
    }
    if (flying) {
      // where the plane has been, and where it will be in two minutes on its present track
      if (trail.length > 1) {
        g.strokeStyle = 'rgba(89,184,255,.9)'; g.lineWidth = 2.5; g.lineJoin = 'round'; g.beginPath();
        let lastX = null;
        for (const q of trail) { const X = px(q.lon), Y = py(q.lat); if (lastX === null || Math.abs(X - lastX) > W / 2) g.moveTo(X, Y); else g.lineTo(X, Y); lastX = X; }
        g.lineTo(px(p.d.lon), py(p.d.lat)); g.stroke();
      }
      if (p.d.gs > 5) {
        const q = Geo.dest(p.d.lat, p.d.lon, p.d.track ?? p.d.hdg, p.d.gs * 120);
        g.strokeStyle = 'rgba(255,255,255,.85)'; g.lineWidth = 1.5; g.setLineDash([3, 4]);
        g.beginPath(); g.moveTo(px(p.d.lon), py(p.d.lat)); g.lineTo(px(p.d.lon) + (px(q.lon) - px(p.d.lon)), py(q.lat)); g.stroke(); g.setLineDash([]);
      }
      for (const t of Life.traffic) { // other planes
        if (t.t <= 0) continue; const q = Frame.toGeo(t.P), X = px(q.lon), Y = py(q.lat); if (!visible(X, Y)) continue;
        g.save(); g.translate(X, Y); g.rotate((t.hd || 0) * DEG); g.fillStyle = '#7fd4ff'; g.strokeStyle = '#000'; g.lineWidth = 1; g.beginPath(); g.moveTo(0, -7); g.lineTo(5, 6); g.lineTo(0, 3); g.lineTo(-5, 6); g.closePath(); g.fill(); g.stroke(); g.restore();
        if (!small) text(t.name, X + 9, Y, '#cfeaff', '500 10px system-ui, sans-serif');
      }
      for (const q of Mission.points || []) if (!q.done && Mission.cur) { const X = px(q.lon), Y = py(q.lat); g.fillStyle = '#7dff9a'; g.strokeStyle = '#000'; g.lineWidth = 1.5; g.beginPath(); g.arc(X, Y, 6, 0, 7); g.fill(); g.stroke(); if (!small) text(q.name, X + 10, Y); }
      for (const a of Game.ai || []) { // race opponents
        const q = Frame.toGeo(a.root.position), X = px(q.lon), Y = py(q.lat);
        g.fillStyle = { Red: '#ff5d5d', Teal: '#33d6c4', Purple: '#b07cff' }[a.name] || '#fff';
        g.beginPath(); g.arc(X, Y, 5, 0, 7); g.fill(); g.strokeStyle = '#000'; g.lineWidth = 1; g.stroke();
        text(a.name, X + 8, Y, '#fff', '600 10px system-ui, sans-serif');
      }
      const X = px(p.d.lon), Y = py(p.d.lat);
      g.save(); g.translate(X, Y); g.rotate(p.d.hdg * DEG);
      g.fillStyle = '#fff'; g.strokeStyle = '#000'; g.lineWidth = 1.5;
      g.beginPath(); g.moveTo(0, -12); g.lineTo(8, 9); g.lineTo(0, 5); g.lineTo(-8, 9); g.closePath(); g.fill(); g.stroke(); g.restore();
      // flight data, top right
      if (small) return;
      const lines = [fmtAlt(p.d.alt), fmtSpeed(p.d.gs) + ' ground speed', 'Track ' + pad3(p.d.track ?? p.d.hdg) + '°'];
      g.textAlign = 'right'; lines.forEach((t, i) => text(t, W - 14, 22 + i * 16, '#fff', '600 12px system-ui, sans-serif')); g.textAlign = 'left';
    }
    if (small) return;
    if (sel) {
      const X = px(sel.lon), Y = py(sel.lat);
      g.strokeStyle = '#3ddc74'; g.lineWidth = 3; g.beginPath(); g.arc(X, Y, 11, 0, 7); g.stroke();
    }
    scaleBar();
    // the map's sources, under the scale (one line per source on narrow screens)
    g.font = '10px system-ui, sans-serif';
    const credit = g.measureText(st.credit).width > W - 30 ? st.credit.split(' · ') : [st.credit];
    credit.forEach((t, i) => text(t, 10, 50 + i * 13, 'rgba(255,255,255,.85)', '10px system-ui, sans-serif'));
    if (z < 3) text('Zoom in to see more airports', 12, H - 40, 'rgba(255,255,255,.8)', '12px system-ui');
  }
  // the same map on another small canvas: the round map while flying, and the pictures in the mission list
  function onto(canvas, lat, lon, zoom, credit) {
    const w = Math.round(canvas.clientWidth), h = Math.round(canvas.clientHeight); if (w < 8 || h < 8) return;
    const keep = [g, W, H, dpr, cx, cy, z, sel, purpose, small];
    dpr = Math.min(devicePixelRatio || 1, 2); if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) { canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr); }
    g = canvas.getContext('2d'); W = w; H = h; cx = wx(lon); cy = wy(lat); z = zoom; sel = null; purpose = 'pick'; small = true;
    if (Game.state === 'flying' && !credit) purpose = 'flight';
    draw(); if (credit) text('Sentinel-2 cloudless by EOX · © OpenStreetMap', 8, H - 10, 'rgba(255,255,255,.75)', '9px system-ui, sans-serif');
    [g, W, H, dpr, cx, cy, z, sel, purpose, small] = keep; dirty = true;
  }
  let miniZ = 12, miniAt = 0;
  function mini(now, p) {
    if (running || now - miniAt < 200) return; miniAt = now; const el = $('mini'), on = settings.minimap === 'on'; if (el.hidden === on) el.hidden = !on; if (!on) return;
    miniZ += (clamp(14.2 - Math.log2(Math.max(25, p.d.gs) / 25) - Math.min(1.6, p.d.agl / 3500), 8.5, 13.6) - miniZ) * 0.06; onto($('miniCanvas'), p.d.lat, p.d.lon, miniZ);
  }
  $('mini').onclick = () => openMap('flight');
  function record(now) {
    const p = Game.plane;
    if (!p || Game.state !== 'flying') return;
    if (p !== trailPlane) { trail.length = 0; trailPlane = p; } // a new flight
    if (now - trailAt < 1000) return;
    trailAt = now;
    const last = trail[trail.length - 1];
    if (!last || Geo.dist(last.lat, last.lon, p.d.lat, p.d.lon) > 25) trail.push({ lat: p.d.lat, lon: p.d.lon });
    if (trail.length > 4000) trail.splice(0, 2000, ...trail.slice(0, 2000).filter((_, i) => i % 2 === 0));
  }
  function loop() {
    if (!running) return;
    requestAnimationFrame(loop);
    if (follow && Game.plane && Game.state === 'flying' && purpose === 'flight') { cx = wx(Game.plane.d.lon); cy = wy(Game.plane.d.lat); }
    if (dirty || purpose === 'flight') { dirty = false; draw(); }
  }
  function info() {
    const from = Game.state === 'flying' && Game.plane ? { lat: Game.plane.d.lat, lon: Game.plane.d.lon } : Airports.byIdent.get(setup.airport);
    if (sel) $('mapInfo').innerHTML = `${apLine(sel)}${purpose !== 'pick' && from ? ` · ${fmtDist(Geo.dist(from.lat, from.lon, sel.lat, sel.lon))}, heading ${pad3(Geo.bearing(from.lat, from.lon, sel.lat, sel.lon))}°` : ''}`;
    else $('mapInfo').textContent = purpose === 'pick' ? 'Tap an airport to start there.' : 'Tap an airport to fly there.';
    const a = $('mapAction'); a.hidden = !sel;
    if (sel) a.textContent = purpose === 'pick' ? `Start at ${sel.ident}` : `Fly to ${sel.ident}`;
    $('mapLayer').textContent = '🗺 ' + style().name;
  }
  // pan, zoom and pick
  const pts = new Map(); let pinch = 0, moved = 0;
  const zoomAt = (dz, X, Y) => { const ox = cx + (X - W / 2) / 2 ** z, oy = cy + (Y - H / 2) / 2 ** z; z = clamp(z + dz, 1, 17); cx = ox - (X - W / 2) / 2 ** z; cy = oy - (Y - H / 2) / 2 ** z; dirty = true; };
  cv.addEventListener('pointerdown', e => { pts.set(e.pointerId, { x: e.clientX, y: e.clientY }); cv.setPointerCapture(e.pointerId); moved = 0; if (pts.size === 2) { const [a, b] = [...pts.values()]; pinch = Math.hypot(a.x - b.x, a.y - b.y); } });
  cv.addEventListener('pointermove', e => {
    const p = pts.get(e.pointerId); if (!p) return;
    const dx = e.clientX - p.x, dy = e.clientY - p.y; p.x = e.clientX; p.y = e.clientY; moved += Math.abs(dx) + Math.abs(dy);
    if (pts.size === 2) { const [a, b] = [...pts.values()], d = Math.hypot(a.x - b.x, a.y - b.y); if (pinch) zoomAt(Math.log2(d / pinch), (a.x + b.x) / 2, (a.y + b.y) / 2); pinch = d; return; }
    cx -= dx / 2 ** z; cy = clamp(cy - dy / 2 ** z, 0, 256); follow = false; dirty = true;
  });
  cv.addEventListener('pointerup', e => {
    const wasOne = pts.size === 1; pts.delete(e.pointerId); if (pts.size < 2) pinch = 0;
    if (!wasOne || moved > 8) return;
    const r = cv.getBoundingClientRect(), X = e.clientX - r.left, Y = e.clientY - r.top;
    let best = null, bd = 22;
    for (const ap of Airports.list) { if (!ap.large && z < 6.5) continue; const d = Math.hypot(px(ap.lon) - X, py(ap.lat) - Y); if (d < bd) { bd = d; best = ap; } }
    sel = best; info(); dirty = true;
  });
  cv.addEventListener('pointercancel', e => { pts.delete(e.pointerId); pinch = 0; });
  cv.addEventListener('wheel', e => { e.preventDefault(); const r = cv.getBoundingClientRect(); zoomAt(-Math.sign(e.deltaY) * 0.5, e.clientX - r.left, e.clientY - r.top); }, { passive: false });
  $('mapZoomIn').onclick = () => zoomAt(1, W / 2, H / 2);
  $('mapZoomOut').onclick = () => zoomAt(-1, W / 2, H / 2);
  $('mapLayer').onclick = () => { const i = STYLES.indexOf(style()); settings.mapStyle = STYLES[(i + 1) % STYLES.length].id; saveSettings(); info(); dirty = true; };
  $('mapCenter').onclick = () => { follow = true; const c = Game.state === 'flying' && Game.plane ? Game.plane.d : Airports.byIdent.get(setup.airport); if (c) { cx = wx(c.lon); cy = wy(c.lat); } dirty = true; };
  $('mapClose').onclick = backOverlay;
  $('mapAction').onclick = () => {
    if (!sel) return;
    if (purpose === 'pick') { chooseAirport(sel.ident); backOverlay(); return; }
    if (Game.state === 'flying') { Game.dest = sel; toast(`Destination: ${sel.ident}. Turn on the autopilot (Z) and press NAV to fly there.`, 'good', 6000); }
    else { setup.dest = sel.ident; renderDest(); }
    backOverlay();
  };
  addEventListener('keydown', e => { // + and − zoom while the map is open
    if (!running || e.target instanceof HTMLInputElement) return;
    if (e.key === '+' || e.key === '=') zoomAt(1, W / 2, H / 2); else if (e.key === '-' || e.key === '_') zoomAt(-1, W / 2, H / 2);
  });
  addEventListener('resize', () => { if (running) resize(); });
  return {
    open(why) {
      purpose = why; sel = null; follow = true;
      const flying = Game.state === 'flying' && Game.plane;
      const c = flying ? Game.plane.d : Airports.byIdent.get(setup.airport);
      cx = wx(c.lon); cy = wy(c.lat); z = flying ? 10 : 4;
      $('mapTitle').textContent = why === 'pick' ? 'Choose an airport' : 'Map';
      openOverlay('mapview');
    },
    start() { if (running) return; running = true; resize(); info(); dirty = true; loop(); },
    stop() { running = false; },
    record, mini, onto,
  };
})();
function openMap(why) { if (Game.state === 'flying') MapView.open(why); }

// ---------- the cockpit controls on screen ----------
const hud = {
  thrFill: $('thrLever').querySelector('.fill'), thrHandle: $('thrLever').querySelector('.handle'),
  flapHandle: $('flapLever').querySelector('.handle'), notches: $('flapLever').querySelector('.notches'), plane: null,
};
function setOn(id, on) { $(id).classList.toggle('on', !!on); }
function updateHud(p) {
  const d = p.def;
  if (hud.plane !== d) {
    hud.plane = d; const n = d.flaps.length;
    hud.notches.innerHTML = d.flapNames.map((nm, i) => { const y = (i / (n - 1)) * 100; return `<i style="top:${y}%"></i><em style="top:${y}%">${nm}</em>`; }).join('');
    $('splBtn').hidden = !d.hasSpoilers;
  }
  const thr = p.thr;
  hud.thrFill.style.height = `calc(${thr * 100}% - 6px)`; hud.thrHandle.style.bottom = thr * 100 + '%';
  hud.thrFill.style.background = p.reverse ? 'linear-gradient(#ff6b6b,#8a1010)' : '';
  $('thrVal').textContent = p.reverse ? 'REV' : Math.round(thr * 100) + '%';
  const n = d.flaps.length; hud.flapHandle.style.bottom = (1 - p.flapIdx / (n - 1)) * 100 + '%';
  $('flapVal').textContent = d.flapNames[p.flapIdx];
  const gb = $('gearBtn'); gb.classList.toggle('down', p.gear > 0.98); gb.classList.toggle('moving', p.gear > 0.02 && p.gear < 0.98);
  $('gearVal').textContent = !d.gearRetract ? 'FIXED' : p.gear > 0.98 ? 'DOWN' : p.gear < 0.02 ? 'UP' : 'MOVING';
  setOn('parkBtn', p.park); setOn('splBtn', p.spoilerCmd || p.spoiler > 0.5); setOn('engBtn', p.engineOn); setOn('lightBtn', p.lights); setOn('smokeBtn', p.smoke); setOn('miniBtn', settings.minimap === 'on'); setOn('checkBtn', settings.check === 'on'); $('speedBtn').textContent = settings.rate + '×';
  setOn('apBtn', AP.on); setOn('hdgBtn', AP.on && AP.hdgMode); setOn('altBtn', AP.on && AP.altMode); setOn('vsBtn', AP.on && AP.vsMode); setOn('spdBtn', AP.spdMode); setOn('navBtn', AP.on && AP.navMode);
  const m = settings.units === 'metric';
  $('hdgVal').textContent = pad3(AP.on ? AP.hdg : p.d.hdg);
  $('altVal').textContent = m ? Math.round(AP.on ? AP.alt : p.d.alt) : Math.round((AP.on ? AP.alt : p.d.alt) * FT / 10) * 10;
  $('vsVal').textContent = m ? (AP.vsMode ? AP.vs : p.d.vs).toFixed(1) : Math.round((AP.vsMode ? AP.vs : p.d.vs) * FPM / 10) * 10;
  $('spdVal').textContent = AP.spdMode ? (m ? Math.round(AP.spd / KT * 3.6) : AP.spd) : (m ? Math.round(p.d.ias * 3.6) : Math.round(p.d.ias * KT));
  $('modeInfo').textContent = modeText(p);
}
function modeText(p) {
  const G_ = Game, c = G_.course, mt = Mission.text(); if (mt) return mt;
  if (G_.mode === 'rings' && c) return G_.ringIdx >= c.rings.length ? `Rings done · ${fmtTime(G_.finishT)}` : `Ring ${G_.ringIdx + 1} of ${c.rings.length} · ${fmtTime(G_.runT)}`;
  if (G_.mode === 'race' && c) {
    if (G_.countdown > 0) return 'Get ready…';
    if (G_.ringIdx >= c.rings.length) return `Finished · ${fmtTime(G_.finishT)}`;
    return `Gate ${G_.ringIdx + 1} of ${c.rings.length} · ${['1st', '2nd', '3rd', '4th'][G_.place() - 1]} · ${fmtTime(G_.runT)}`;
  }
  if (G_.mode === 'landing') {
    if (G_.land && G_.land.done) return 'Landing done';
    if (G_.land) return 'Brake to a stop';
    const thr = Airports.threshold(G_.end);
    return `Runway ${G_.end.id} · ${fmtDist(Geo.dist(p.d.lat, p.d.lon, thr.lat, thr.lon))}`;
  }
  if (G_.dest) {
    const dd = Geo.dist(p.d.lat, p.d.lon, G_.dest.lat, G_.dest.lon), ete = p.d.gs > 20 ? dd / p.d.gs : 0;
    return `${G_.dest.ident} · ${fmtDist(dd)}${ete ? ' · ' + (ete > 3600 ? (ete / 3600).toFixed(1) + ' h' : Math.ceil(ete / 60) + ' min') : ''}${+settings.rate > 1 ? ' · ' + settings.rate + '×' : ''}`;
  }
  return `${fmtClock(Env.time)}${+settings.rate > 1 ? ' · ' + settings.rate + '×' : ''}`;
}

// ---------- the menu background: a slow flight around a famous airport ----------
const attract = { lat: 0, lon: 0, ground: 0, a: 0, set: false };
function runAttract(dt) {
  if (!attract.set) {
    const pick = ['LOWI', 'NZQN', 'KSFO', 'LPMA', 'TNCM', 'VHHH', 'KLAS', 'LSZH'].filter(id => Airports.byIdent.has(id));
    const ap = Airports.byIdent.get(pick[Math.floor(Math.random() * pick.length)]) || Airports.list[0];
    attract.lat = ap.lat; attract.lon = ap.lon; attract.ground = ap.elev; attract.set = true;
    Env.baseElev = ap.elev; Env.time = 15.5; setWeather('few', 'light');
  }
  if (attract.set === 'here' || Geo.dist(Frame.lat, Frame.lon, attract.lat, attract.lon) > 4000) { attract.set = true; World.setOrigin(attract.lat, attract.lon); }
  attract.a += dt * 0.025;
  const C = Frame.fromGeo(attract.lat, attract.lon, attract.ground + 150, new THREE.Vector3());
  camera.position.set(C.x + Math.sin(attract.a) * 2600, C.y + 750, C.z + Math.cos(attract.a) * 2600);
  const g = Frame.toGeo(camera.position), gh = Terrain.heightAt(g.lat, g.lon).h;
  if (g.h < gh + 250) camera.position.y += gh + 250 - g.h;
  camera.up.set(0, 1, 0); camera.lookAt(C);
  if (camera.fov !== 60) { camera.fov = 60; camera.updateProjectionMatrix(); }
}

// ---------- the main loop ----------
let last = performance.now(), hudT = 0, perfT = 0, perfN = 0, dynScale = 1, viewShift = 0;
const camGeo = { lat: 0, lon: 0, h: 0 };
function frame(now) {
  requestAnimationFrame(frame);
  const dt = Math.min(0.1, Math.max(0.0005, (now - last) / 1000)); last = now;
  const t = now / 1000, p = Game.plane, top = topOverlay();
  if (!Input.active) Input.pollMenus(dt);
  if (Game.state === 'flying' && p) {
    if (!top) {
      const inp = Input.update(dt, p);
      p.brake = inp.brake;
      // faster simulation speeds run several normal steps, so the autopilot stays smooth
      const k = clamp(Math.round(+settings.rate || 1), 1, 8);
      for (let i = 0; i < k && Game.plane === p && Game.state === 'flying'; i++) {
        const ctl = { e: inp.e, a: inp.a, r: inp.r };
        const ap = AP.update(dt, p, Game.dest, inp.user);
        if (ap) { ctl.e = ap.e; ctl.a = ap.a; if (ap.thr != null) p.thr = ap.thr; }
        else { const s = p.stick(inp.e, inp.a); ctl.e = s.e; ctl.a = s.a; }
        if (settings.autorudder === 'on' && !inp.manualRudder) ctl.r = p.onGround ? inp.a : clamp((p.beta || 0) * 5 + ctl.a * 0.15, -0.8, 0.8);
        if (Game.countdown <= 0) p.simulate(dt, ctl);
        World.follow(p.pos);
        Game.update(dt);
        if (topOverlay()) break; // a result came up
      }
      Radio.update(dt); Checklist.update(dt);
    } else if (top === 'replay') { World.follow(p.pos); Replay.update(dt); }
    MapView.record(now); if (!$('hud').hidden) MapView.mini(now, p);
  } else if (Game.state === 'loading' && p) {
    Game.loadT += dt;
    World.follow(p.pos); p.sense(); p.readouts(0);
    const ready = Terrain.readyAround(p.d.lat, p.d.lon, 13) && AirportScene.active.size > 0;
    setLoad(`Loading the ground around ${Game.ap.ident}…`, 0.2 + 0.78 * Math.min(1, Game.loadT / 15));
    $('loadSkip').hidden = Game.loadT < 5;
    if ((ready && Game.loadT > 0.8) || Game.loadT > 25) Game.begin();
  }
  const inFlight = p && (Game.state === 'flying' || Game.state === 'loading');
  if (inFlight) {
    if (!p.crashed) p.sync(dt); else PlaneFX.update(top ? 0 : dt);
    if (Photo.on) Photo.camera(); else Cam.update(dt, p);
    if (p.crashed) p.root.visible = false;
  } else if (Game.state === 'menu') runAttract(dt);
  // centre the 3D view in the space above the instruments
  const shift = inFlight && Game.state === 'flying' && !Photo.on && !Replay.on ? Math.round(clamp((innerHeight - Panel.top) * 0.42, 0, innerHeight * 0.22)) : 0;
  if (shift !== viewShift || (shift && camera.view && camera.view.fullHeight !== innerHeight)) {
    viewShift = shift;
    if (shift) camera.setViewOffset(innerWidth, innerHeight, 0, shift, innerWidth, innerHeight); else camera.clearViewOffset();
  }
  Frame.toGeo(camera.position, camGeo);
  Terrain.update(camera.position, t);
  Real3D.update(t, camera.position);
  AirportScene.update(t, camera.position, camGeo);
  updateEnv(Game.state === 'flying' && top ? 0 : dt * (Game.state === 'flying' ? +settings.rate || 1 : 1), camGeo.h, Terrain.heightAt(camGeo.lat, camGeo.lon).h);
  Life.update(Game.state === 'flying' && top ? 0 : dt, t);
  earth.matrixWorldNeedsUpdate = true;
  if (top === 'setup') PlanePreview.draw(t, dt);
  renderer.render(scene, camera);
  Panel.draw(Game.state === 'flying' && !Photo.on && !Replay.on ? p : null, Game);
  Sound.update(Game.state === 'flying' ? p : null, !!top && top !== 'replay');
  hudT += dt; if (hudT > 0.1 && Game.state === 'flying' && p) { hudT = 0; updateHud(p); }
  // keep the frame rate up on slow machines by drawing fewer pixels
  perfT += dt; perfN++;
  if (perfT > 2 && !(DEBUG && params.has('sharp'))) {
    const avg = perfT / perfN; perfT = perfN = 0; let s = dynScale;
    if (avg > 1 / 24 && s > 0.5) s *= 0.85; else if (avg < 1 / 50 && s < 1) s = Math.min(1, s * 1.1);
    if (s !== dynScale) { dynScale = s; renderer.setPixelRatio(pixelScale * dynScale); renderer.setSize(innerWidth, innerHeight, false); }
  }
}
Events.on('resize', () => { if (dynScale !== 1) { renderer.setPixelRatio(pixelScale * dynScale); renderer.setSize(innerWidth, innerHeight, false); } });

// ---------- start ----------
document.addEventListener('visibilitychange', () => { if (document.hidden && Game.state === 'flying' && !topOverlay()) openPause(); });
if (settings.tilt === 'on' && IS_TOUCH) Input.setTilt(true);
setLoad('Ready', 1);
const quick = params.get('mode');
if (quick && MODE_TITLES[quick]) {
  // e.g. ?mode=free&ap=KSFO&plane=trainer&start=runway  (handy links and tests)
  Object.assign(setup, { mode: quick, airport: params.get('ap') || setup.airport, plane: params.get('plane') || setup.plane, start: params.get('start') || setup.start, runway: params.get('rwy') || '', dest: params.get('dest') || '', weather: params.get('wx') || setup.weather, wind: params.get('wind') || setup.wind, time: +(params.get('time') ?? setup.time) });
  openSetup(quick);
  if (params.has('auto')) $('setupGo').click();
} else showOnly('menu');
requestAnimationFrame(frame);
if (DEBUG) window.FS = { Game, AP, Cam, PlaneFX, showResult, Career, CAREER, Mission, Life, Replay, Photo, Radio, Checklist, Failures, LiveWeather, openCareer, Terrain, OSM, Real3D, Airports, AirportScene, Env, Input, settings, camera, scene, renderer, World, Frame, Geo, PLANES, setWeather, MapView, toMenu };
