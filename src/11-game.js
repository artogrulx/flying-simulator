// ===== Game: setting up flights, the modes, cockpit actions =====
const rand = (a, b) => a + Math.random() * (b - a);
const RACER_COLORS = [['#e63946', '#f1faee', '#1d3557'], ['#2a9d8f', '#e9c46a', '#264653'], ['#8338ec', '#ffbe0b', '#3a0ca3']];
const Game = {
  state: 'menu', mode: 'free', plane: null, setup: null, dest: null, paused: false, t: 0, markers: [], countdown: 0,
  course: null, ringIdx: 0, runT: 0, ai: [], land: null, flown: 0, toastAt: {}, arrived: false, revHold: 0, fx: null,

  // ---------- starting a flight ----------
  async start(setup) {
    this.setup = setup; this.mode = setup.mode; this.state = 'placing'; this.paused = false;
    showOnly('loading'); setLoad('Getting ready…', 0.05);
    this.clear();
    const def = PLANES.find(p => p.id === setup.plane) || PLANES[0];
    const ap = Airports.byIdent.get(setup.airport) || Airports.byIdent.get('KSFO') || Airports.list[0];
    const ends = Airports.ends(ap); let end = ends.find(e => e.id === setup.runway) || ends.reduce((b, e) => e.rw.len > b.rw.len + 1 ? e : b);
    if (!Frame.B) World.setOrigin(ap.lat, ap.lon);
    const live = setup.weather === 'live' ? await LiveWeather.get(ap.lat, ap.lon) : null; if (this.setup !== setup) return;
    this.ap = ap; this.end = end; this.dest = setup.dest ? Airports.byIdent.get(setup.dest) || null : null;
    // weather and time
    Env.day = Math.floor((Date.now() - Date.UTC(new Date().getUTCFullYear(), 0, 1)) / 864e5);
    if (setup.mission) Env.day = ap.lat >= 0 ? 115 : 298; // missions always fly in spring, so the light is the same all year
    Env.time = setup.time; Env.baseElev = ap.elev;
    Env.windDir = live ? live.dir : wrap360(end.hdg + rand(-35, 35));
    // the plane
    const p = this.plane = new Aircraft(def, liveryOf(def.id, (setup.livery || {})[def.id] | 0));
    p.root.visible = false;
    const thr = Airports.threshold(end);
    World.setOrigin(thr.lat, thr.lon);
    setWeather(live ? live.weather : setup.weather === 'live' ? 'few' : setup.weather, live ? live.wind : setup.wind);
    if (live) { Env.windSpeed = live.speed; Env.live = live; } else if (setup.weather === 'live') toast('The real weather could not be reached. Flying with a few clouds instead.', 'warn', 6000);
    AP.on = false; AP.navMode = false; AP.vsMode = false; AP.spdMode = false; AP.spd = 0;
    let startType = this.mode === 'free' ? setup.start : this.mode === 'landing' ? 'approach' : 'air';
    setLoad('Planning the flight…', 0.12);
    if (this.mode === 'rings' || this.mode === 'race') {
      const race = this.mode === 'race';
      const fast = def.engine === 'jet';
      const spacing = race ? (fast ? 3200 : def.id === 'aero' ? 1600 : 1300) : (fast ? 2400 : def.id === 'aero' ? 1000 : 800);
      const radius = race ? (fast ? 130 : 65) : (fast ? 90 : def.id === 'aero' ? 28 : 36);
      const start = Airports.pointAt(end.rw, end.dir * (end.rw.len / 2 + 1200));
      this.course = await makeCourse(start, end.hdg, race ? 10 : 12, spacing, radius, fast ? 250 : 130, fast ? 600 : 380, fast ? 0.07 : 0.12);
      this.ringIdx = 0;
      const c0 = this.course.rings[0];
      World.setOrigin(start.lat, start.lon);
      this.placeAir(start.lat, start.lon, Math.max(c0.alt, this.course.startGround + (fast ? 300 : 150)), end.hdg, race ? 0.9 : 0.8);
      buildCourseMeshes(this.course, race);
      if (race) this.makeRacers(def);
    } else if (startType === 'approach') {
      const dist = def.engine === 'jet' ? 6500 : 2800;
      const pt = Airports.pointAt(end.rw, thr.along - end.dir * dist);
      World.setOrigin(pt.lat, pt.lon);
      this.placeApproach(pt, thr.elev + 15 + dist * Math.tan(3 * DEG), end.hdg);
    } else if (startType === 'air') {
      const pt = Airports.pointAt(end.rw, end.dir * (end.rw.len / 2 + 3000));
      World.setOrigin(pt.lat, pt.lon);
      let ground = 0;
      for (const k of [0, 3000, 6000, 10000]) { const q = Geo.dest(pt.lat, pt.lon, end.hdg, k); ground = Math.max(ground, await Terrain.heightSoon(q.lat, q.lon, 10)); }
      this.placeAir(pt.lat, pt.lon, Math.max(ap.elev + (def.engine === 'jet' ? 900 : 600), ground + (def.engine === 'jet' ? 700 : 450)), end.hdg, def.engine === 'jet' ? 0.75 : 0.85);
    } else if (startType === 'glide') { // no engine: high above the airport, a little to the side
      const pt = Airports.pointAt(end.rw, 0, (def.engine === 'jet' ? 5200 : 1100) * end.dir); World.setOrigin(pt.lat, pt.lon);
      this.placeAir(pt.lat, pt.lon, ap.elev + setup.mission.goal / FT, end.hdg, 0.7);
      p.vel.multiplyScalar(Math.max(1.35 * def.vs1, def.vy) / KT / Math.max(1, p.vel.length()) * Math.sqrt(1.225 / atmosphere(ap.elev + setup.mission.goal / FT).rho));
    } else this.placeRunway(end);
    this.startType = startType;
    p.events.length = 0;
    Cam.set(1);
    Cam.update(0.016, p);
    this.state = 'loading'; this.loadT = 0; Terrain.loading = true;
    this.t = 0; this.runT = 0; this.flown = 0; this.arrived = false; this.land = null; this.prev = p.pos.clone();
    this.countdown = 0;
  },
  placeRunway(end) {
    const p = this.plane, d = p.def, inset = 25 + d.len * 0.5, thr = Airports.threshold(end, inset);
    const h = thr.elev + 0.05 - d.nose[1] - d.compress * 0.85;
    Frame.fromGeo(thr.lat, thr.lon, h, p.pos);
    p.setHeading(end.hdg); p.vel.set(0, 0, 0); p.omega.set(0, 0, 0);
    p.flapIdx = d.takeoffFlaps; p.flap = d.flaps[p.flapIdx]; p.gear = p.gearCmd = 1; p.thr = 0; p.park = false;
    p.trim = p.trimFor(d.vr * 1.25 / KT, 0, thr.elev).trim; // take-off trim
    p.settleEngine(); p.onGround = true; p.airTime = 0;
  },
  placeAir(lat, lon, alt, hdg, speedK) {
    const p = this.plane, d = p.def;
    Frame.fromGeo(lat, lon, alt, p.pos);
    p.flapIdx = 0; p.flap = 0; if (d.gearRetract) p.gear = p.gearCmd = 0;
    // never start slower than a safe margin above the clean stall (the airliner's low-level speed used to be right at it)
    const V = Math.max(Math.min(d.vcruise, d.vno) * speedK / KT * (d.engine === 'jet' && alt < 3500 ? 0.62 : 1), 1.3 * d.vs1 / KT);
    const tr = p.trimFor(V, 0, alt);
    p.setHeading(hdg, tr.alpha * RAD);
    p.vel.set(0, 0, -V).applyQuaternion(new THREE.Quaternion().setFromEuler(new THREE.Euler(0, -hdg * DEG, 0, 'YXZ')));
    p.thr = tr.thr; p.trim = tr.trim; p.settleEngine(); p.onGround = false; p.airTime = 5; p.omega.set(0, 0, 0);
  },
  placeApproach(pt, alt, hdg) {
    const p = this.plane, d = p.def;
    Frame.fromGeo(pt.lat, pt.lon, alt, p.pos);
    p.flapIdx = d.approachFlaps; p.flap = d.flaps[p.flapIdx]; p.gear = p.gearCmd = 1;
    const V = d.vapp / KT, tr = p.trimFor(V, -3, alt);
    p.setHeading(hdg, tr.alpha * RAD - 3);
    p.vel.set(0, 0, -V).applyQuaternion(new THREE.Quaternion().setFromEuler(new THREE.Euler(-3 * DEG, -hdg * DEG, 0, 'YXZ')));
    p.thr = tr.thr; p.trim = tr.trim; p.settleEngine(); p.onGround = false; p.airTime = 5; p.omega.set(0, 0, 0);
  },
  clear() {
    Career.closeFlight(); Mission.clear(); Life.clear(); Replay.clear();
    if (this.plane) { this.plane.dispose(); this.plane = null; }
    for (const a of this.ai) { scene.remove(a.root); PlaneModel.dispose(a.root); }
    this.ai = [];
    if (this.course && this.course.group) earth.remove(this.course.group);
    this.course = null; this.markers = [];
    if (this.fx) { scene.remove(this.fx.group); this.fx = null; }
    AirportScene.clear();
  },
  begin() {
    this.state = 'flying'; Terrain.loading = false; this.plane.root.visible = true; this.warnedFuel = 0;
    Career.newFlight(); Life.begin(); Checklist.begin(); Failures.plan(); Radio.begin();
    showOnly(null); Panel.relayout(); hud.plane = null;
    const tips = {
      free: this.startType === 'runway' ? 'Full throttle (F4 or hold =), then pull back gently at ' + Math.round(this.plane.def.vr) + ' kt.' : 'You are flying. Press Z for the autopilot, M for the map.',
      rings: 'Fly through the rings in order. The arrow points to the next one.',
      landing: 'Follow the runway. Aim for 2 white and 2 red PAPI lights. Land softly, then brake (B).',
      race: 'Race through the gates. Beat the computer pilots to the last gate!',
    };
    if (!this.setup.mission) toast(tips[this.mode], 'good', 6000);
    if (Env.live) toast(`Real weather at ${this.ap.ident}: ${Math.round(Env.live.temp)}°C, wind ${pad3(Env.live.dir)}° ${Math.round(Env.live.speed * KT)} kt (MET Norway)`, '', 8000);
    Mission.begin();
    if (this.mode === 'race') { this.countdown = 3.999; bigMsg('3'); Sound.click(); }
    if (this.dest && this.mode === 'free' && !this.setup.mission) toast(`Destination: ${this.dest.ident} ${this.dest.name}. Press N with the autopilot on (Z) to follow the route.`, '', 7000);
  },
  restart() { if (this.setup) { closeOverlays(); this.start(this.setup); } },

  makeRacers(def) {
    const c = this.course, start = c.startEcef;
    const pts = [new THREE.Vector3(...start), ...c.rings.map(r => new THREE.Vector3(...r.ecef))];
    // a little extra after the last gate so racers fly through it
    const last = c.rings[c.rings.length - 1], beyond = Geo.dest(last.lat, last.lon, last.hdg, 1500);
    pts.push(new THREE.Vector3(...Geo.ecef(beyond.lat, beyond.lon, last.alt)));
    const curve = new THREE.CatmullRomCurve3(pts, false, 'centripetal');
    const L = curve.getLength(), uGate = c.rings.map(r => {
      const P = new THREE.Vector3(...r.ecef); let best = 0, bd = Infinity;
      for (let i = 0; i <= 3000; i++) { const u = i / 3000, dd = curve.getPointAt(u).distanceToSquared(P); if (dd < bd) { bd = dd; best = u; } }
      return best;
    });
    c.curve = curve; c.L = L; c.uGate = uGate;
    const base = Math.min(def.vcruise, def.vno) / KT;
    const offs = [[-70, 0, 60], [70, 0, 60], [0, 25, 160]];
    this.ai = [0.86, 0.92, 0.97].map((k, i) => {
      const m = PlaneModel.build(def, RACER_COLORS[i]);
      scene.add(m.root);
      return { root: m.root, parts: m.parts, u: 0, v: base * k * rand(0.98, 1.02), off: new THREE.Vector3(...offs[i]), done: null, name: ['Red', 'Teal', 'Purple'][i], hdg: null, bank: 0 };
    });
  },
  updateRacers(dt) {
    const c = this.course; if (!c || !c.curve) return;
    const P = new THREE.Vector3(), T = new THREE.Vector3(), E = [0, 0, 0];
    for (const a of this.ai) {
      if (this.countdown <= 0 && a.u < 1) { a.u = Math.min(1, a.u + a.v * dt / c.L); if (a.u >= c.uGate[c.uGate.length - 1] && !a.done) a.done = this.runT; }
      const pt = c.curve.getPointAt(a.u), tg = c.curve.getTangentAt(Math.min(a.u, 0.999));
      E[0] = pt.x; E[1] = pt.y; E[2] = pt.z; Frame.fromEcef(E, P);
      Frame.dirFromEcef([tg.x, tg.y, tg.z], T);
      const fade = 1 - smooth(0, 2500, a.u * c.L);
      const hd = Math.atan2(T.x, -T.z) * RAD, pitch = Math.asin(clamp(T.y, -1, 1)) * RAD;
      const off = a.off.clone().applyEuler(new THREE.Euler(0, -hd * DEG, 0)).multiplyScalar(fade);
      a.root.position.copy(P).add(off);
      if (a.hdg != null && dt > 0) { const rate = wrap180(hd - a.hdg) / dt; a.bank = lerp(a.bank, clamp(Math.atan(a.v * rate * DEG / G) * RAD, -60, 60), 1 - Math.exp(-dt * 2)); }
      a.hdg = hd;
      a.root.quaternion.setFromEuler(new THREE.Euler(pitch * DEG, -hd * DEG, -a.bank * DEG, 'YXZ'));
      PlaneModel.spin(a.parts, 2400, dt); PlaneModel.lights(a.root, a.parts, true, this.runT + a.v, false, true, false); PlaneModel.shadow(a.root, a.parts, null, false, this.plane.def.len);
      a.pos = a.root.position;
    }
  },

  // ---------- cockpit actions ----------
  action(name, arg) {
    const p = this.plane;
    if (name === 'pause') return this.togglePause();
    if (name === 'map') return openMap('flight');
    if (name === 'back') return backOverlay();
    if (name === 'restart') return this.restart();
    if (name === 'mute') { Sound.muted = !Sound.muted; $('muteBtn').classList.toggle('on', !Sound.muted); return; }
    if (name === 'panel') { settings.panel = { classic: 'compact', compact: 'off', off: 'classic' }[settings.panel]; saveSettings(); Panel.relayout(); toast('Instruments: ' + { classic: 'classic gauges', compact: 'compact display', off: 'hidden' }[settings.panel]); return; }
    if (name === 'tilt') { Input.setTilt(!Input.tilt.on).then(on => toast(on ? 'Tilt steering on: hold the phone like a wheel. Tilt it toward you to climb.' : 'Tilt steering off.')); return; }
    if (name === 'check') return Checklist.toggle();
    if (name === 'minimap') { settings.minimap = settings.minimap === 'on' ? 'off' : 'on'; saveSettings(); return; }
    if (name === 'replay') return Replay.open();
    if (name === 'photo') return Photo.open();
    if (name === 'speed') { const L = ['1', '2', '4', '8']; settings.rate = L[(L.indexOf(String(settings.rate)) + 1) % 4]; saveSettings(); $('speedBtn').textContent = settings.rate + '×'; toast('Simulation speed ' + settings.rate + '×'); return; }
    if (name === 'apToggle') { $('apbar').classList.toggle('closed'); return; }
    if (name === 'view') return Cam.set(Cam.mode + (arg || 1));
    if (name === 'viewSet') return Cam.set(arg);
    if (!p || p.crashed || this.state !== 'flying') return;
    const d = p.def;
    switch (name) {
      case 'throttleSet': p.thr = clamp(arg, 0, 1); p.reverse = false; break;
      case 'throttleStep': {
        if (p.reverse) { p.thr = clamp(p.thr - arg, 0, 1); if (p.thr <= 0 && arg > 0) p.reverse = false; break; }
        p.thr = clamp(p.thr + arg, 0, 1);
        if (arg < 0 && p.thr <= 0 && d.hasReverse && p.onGround) { this.revHold += -arg / 0.5; if (this.revHold > 0.35) { p.reverse = true; this.revHold = 0; toast('Reverse thrust'); } }
        else if (arg > 0) this.revHold = 0;
        break;
      }
      case 'flapsUp': if (p.flapIdx > 0) { p.flapIdx--; Sound.click(); } break;
      case 'flapsDown': if (p.flapIdx < d.flaps.length - 1) { p.flapIdx++; Sound.click(); if (d.flaps[p.flapIdx] > 0 && p.d.ias * KT > d.vfe + 10) toast('Too fast for flaps: slow below ' + Math.round(d.vfe) + ' kt.', 'warn'); } break;
      case 'flapsSet': p.flapIdx = clamp(arg, 0, d.flaps.length - 1); Sound.click(); break;
      case 'flapsLever': { const i = Math.round((1 - arg) * (d.flaps.length - 1)); if (i !== p.flapIdx) { p.flapIdx = i; Sound.click(); } break; }
      case 'gear':
        if (!d.gearRetract) { toast('This plane’s wheels are fixed: they always stay down.'); break; }
        if (p.onGround && p.gearCmd === 1) { toast('You cannot raise the gear on the ground.', 'warn'); break; }
        p.gearCmd = p.gearCmd ? 0 : 1; Sound.gear(); toast(p.gearCmd ? 'Gear down' : 'Gear up'); break;
      case 'park': p.park = !p.park; Sound.click(); toast(p.park ? 'Parking brake on' : 'Parking brake off'); break;
      case 'spoilers': if (!d.hasSpoilers) { toast('This plane has no spoilers.'); break; } p.spoilerCmd = p.spoilerCmd ? 0 : 1; Sound.click(); toast(p.spoilerCmd ? 'Spoilers out' : 'Spoilers in'); break;
      case 'trim': p.trim = clamp(p.trim + arg, -1, 1); break;
      case 'trimUp': p.trim = clamp(p.trim + 0.025, -1, 1); break;
      case 'trimDn': p.trim = clamp(p.trim - 0.025, -1, 1); break;
      case 'engine': if (p.fail.engine) { toast('The engine will not start again.', 'warn'); break; } if (p.fuel <= 0 && !p.engineOn) { toast('The tanks are empty.', 'warn'); break; } p.engineOn = !p.engineOn; Sound.click(); toast(p.engineOn ? 'Engine on' : 'Engine off'); break;
      case 'lights': p.lights = !p.lights; Sound.click(); break;
      case 'drop': Mission.drop(); break;
      case 'smoke': p.smoke = !p.smoke; Sound.click(); break;
      case 'ap': if (p.fail.ap) { toast('The autopilot has failed.', 'warn'); break; } if (AP.on) { AP.disengage('Autopilot off.'); } else if (p.onGround) toast('Take off first, then turn on the autopilot.'); else AP.engage(p); break;
      case 'hdg': AP.hdgMode = !AP.hdgMode; if (AP.hdgMode) { AP.navMode = false; if (!AP.on && !p.onGround) AP.engage(p); } break;
      case 'alt': AP.altMode = !AP.altMode; if (AP.altMode) { AP.vsMode = false; AP.alt = Math.round(p.d.alt * FT / 100) * 100 / FT; if (!AP.on && !p.onGround) AP.engage(p); } break;
      case 'vs': AP.vsMode = !AP.vsMode; if (AP.vsMode) { AP.altMode = false; AP.vs = Math.round(p.d.vs * FPM / 100) * 100 / FPM; if (!AP.on && !p.onGround) AP.engage(p); } else AP.altMode = true; break;
      case 'spd': AP.spdMode = !AP.spdMode; if (AP.spdMode) { if (!AP.spd) AP.spd = Math.round(p.d.ias * KT); AP.tInt = p.thr; } break;
      case 'nav': if (!this.dest) { toast('Choose a destination first: open the map (M) and tap an airport.'); break; } AP.navMode = !AP.navMode; if (AP.navMode) { AP.hdgMode = false; if (!AP.on && !p.onGround) AP.engage(p); } else AP.hdgMode = true; break;
      case 'hdg+': AP.hdg = wrap360(AP.hdg + 1); break; case 'hdg-': AP.hdg = wrap360(AP.hdg - 1); break;
      case 'alt+': AP.alt += settings.units === 'metric' ? 50 : 100 / FT; break; case 'alt-': AP.alt = Math.max(0, AP.alt - (settings.units === 'metric' ? 50 : 100 / FT)); break;
      case 'vs+': AP.vs += settings.units === 'metric' ? 0.5 : 100 / FPM; AP.vsMode = true; AP.altMode = false; break;
      case 'vs-': AP.vs -= settings.units === 'metric' ? 0.5 : 100 / FPM; AP.vsMode = true; AP.altMode = false; break;
      case 'spd+': AP.spd = (AP.spd || Math.round(p.d.ias * KT)) + 1; break; case 'spd-': AP.spd = Math.max(40, (AP.spd || Math.round(p.d.ias * KT)) - 1); break;
    }
  },
  togglePause(force) {
    if (this.state !== 'flying') return;
    this.paused = force ?? !this.paused;
    if (this.paused) { openPause(); } else closeOverlays();
  },

  // ---------- every frame ----------
  update(dt) {
    const p = this.plane; if (!p) return;
    this.t += dt;
    for (const ev of p.events.splice(0)) this.onEvent(ev);
    if (p.crashed) { this.updateFx(dt); return; }
    if (this.countdown > 0) {
      const a = Math.ceil(this.countdown); this.countdown -= dt; const b = Math.ceil(this.countdown);
      if (b !== a) { if (b > 0) { Sound.click(); bigMsg(String(b)); } else { Sound.chime(); bigMsg('GO!', 900); } }
    } else this.runT += dt;
    this.flown += p.d.gs * dt;
    this.markers = [];
    Career.tick(dt); Replay.record(dt / clamp(+settings.rate || 1, 1, 8)); Failures.update(dt);
    if (p.fuel < 0.12 && this.warnedFuel < 1) { this.warnedFuel = 1; toast('Fuel is low. Land soon: the tanks are filled when you stop on a runway.', 'warn', 7000); Sound.warn(); }
    if (p.fuel <= 0 && this.warnedFuel < 2) { this.warnedFuel = 2; toast('OUT OF FUEL! Glide down and land.', 'warn', 8000); Sound.warn(); }
    if (this.mode === 'rings' || this.mode === 'race') this.updateCourse(dt);
    if (this.mode === 'race') this.updateRacers(dt);
    if (this.mode === 'landing') this.updateLanding(dt);
    Mission.update(dt);
    if (this.dest && this.mode === 'free') {
      const dd = Geo.dist(p.d.lat, p.d.lon, this.dest.lat, this.dest.lon);
      if (dd < 80000 && dd > 1500) this.markers.push({ pos: Frame.fromGeo(this.dest.lat, this.dest.lon, this.dest.elev + 30, new THREE.Vector3()), label: `${this.dest.ident} ${fmtDist(dd)}`, color: '#ffb84d' });
      if (!this.setup.mission && !this.arrived && p.onGround && p.d.gs < 2 && dd < 5000 && this.t > 20) {
        this.arrived = true; Sound.win();
        showResult('You arrived!', `<p>Welcome to <b>${esc(this.dest.name)}</b> (${this.dest.ident}).</p><div class="score"><span>Flight time</span><b>${fmtTime(this.t)}</b><span>Distance flown</span><b>${fmtDist(this.flown)}</b></div>`, { fly: true });
      }
    }
    // stall buffet on the controller
    if (p.stallWarn && (this.t % 0.4) < dt) PadHID.rumble(180, 0.25, 0.6);
    const light = p.crashed || p.stallWarn ? [255, 0, 0] : AP.on ? [0, 200, 255] : p.onGround ? [0, 255, 60] : [0, 60, 255];
    PadHID.light(...light);
  },
  onEvent(ev) {
    const p = this.plane;
    if (ev.type === 'touchdown') {
      const fpm = Math.round(-ev.vs * FPM), k = clamp(-ev.vs / 4, 0, 1);
      Sound.thud(k); if (p.d.gs > 20) Sound.screech();
      PadHID.rumble(250, k, 0.4 + k * 0.4);
      const g = this.gradeTouchdown(ev); Career.touchdown(ev, g);
      if (this.mode === 'landing') this.scoreTouchdown(ev, g);
      else toast(`Touchdown: ${settings.units === 'metric' ? (-ev.vs).toFixed(1) + ' m/s' : fpm + ' ft/min'}${fpm < 120 ? ' — butter!' : fpm < 300 ? ' — nice' : fpm < 600 ? ' — firm' : ' — hard!'}`, fpm < 600 ? 'good' : 'warn');
    } else if (ev.type === 'scrape') { toast('Scrape! Careful near the ground.', 'warn'); Sound.thud(0.3); }
    else if (ev.type === 'crash') {
      Career.crashed(); Sound.crash(); PadHID.rumble(900, 1, 1); PadHID.light(255, 0, 0);
      this.explode(); AP.disengage();
      setTimeout(() => { if (this.plane && this.plane.crashed) showResult('Crashed', `<p>${esc(ev.reason)}</p>`, { retry: true }); }, 1800);
    }
  },
  explode() {
    const p = this.plane, g = new THREE.Group(); g.position.copy(p.pos);
    const parts = [];
    for (let i = 0; i < 10; i++) {
      const fire = i < 4, s = new THREE.Sprite(new THREE.SpriteMaterial({ map: PlaneModel.glowTex, color: fire ? 0xff8a2a : 0x333333, transparent: true, depthWrite: false, blending: fire ? THREE.AdditiveBlending : THREE.NormalBlending, opacity: 0.9 }));
      s.position.set(rand(-1, 1), rand(0, 1), rand(-1, 1)).multiplyScalar(p.def.len * 0.3);
      parts.push({ s, v: new THREE.Vector3(rand(-1, 1), rand(0.5, 2), rand(-1, 1)).multiplyScalar(fire ? 6 : 3), grow: fire ? 6 : 4, life: fire ? 1.6 : 6, fire });
      g.add(s);
    }
    p.root.visible = false; scene.add(g); this.fx = { group: g, parts, t: 0 };
  },
  updateFx(dt) {
    if (!this.fx) return; this.fx.t += dt;
    for (const q of this.fx.parts) { q.s.position.addScaledVector(q.v, dt); const k = this.fx.t / q.life; q.s.scale.setScalar(this.plane.def.len * (0.4 + k * q.grow * 0.3)); q.s.material.opacity = Math.max(0, 0.9 * (1 - k)); }
  },

  // ---------- rings and race gates ----------
  updateCourse(dt) {
    const p = this.plane, c = this.course; if (!c) return;
    const n = c.rings.length;
    if (this.ringIdx < n) {
      const r = c.rings[this.ringIdx];
      const C = Frame.fromEcef(r.ecef, new THREE.Vector3()), N = Frame.dirFromEcef(r.normal, new THREE.Vector3());
      const s0 = this.prev.clone().sub(C).dot(N), s1 = p.pos.clone().sub(C).dot(N);
      if (s0 < 0 && s1 >= 0) {
        const x = this.prev.clone().lerp(p.pos, s0 / (s0 - s1));
        if (x.distanceTo(C) <= r.radius) {
          this.ringIdx++; Sound.chime(); PadHID.rumble(120, 0.2, 0.5);
          r.mesh.material = c.passMat; r.mesh.visible = this.mode === 'race';
          if (this.ringIdx === n) this.finishCourse();
        } else if (x.distanceTo(C) < r.radius * 5) toast('Missed! Turn around and fly through the ring.', 'warn');
      }
      for (let i = 0; i < n; i++) if (i >= this.ringIdx) c.rings[i].mesh.material = i === this.ringIdx ? c.nextMat : i === this.ringIdx + 1 ? c.soonMat : c.laterMat;
      if (this.ringIdx < n) this.markers.push({ pos: Frame.fromEcef(c.rings[this.ringIdx].ecef, new THREE.Vector3()), label: `${this.ringIdx + 1}/${n} · ${fmtDist(Geo.dist(p.d.lat, p.d.lon, c.rings[this.ringIdx].lat, c.rings[this.ringIdx].lon))}`, color: '#ffd23f' });
    }
    this.prev.copy(p.pos);
  },
  progress() { // player's place along the race
    const c = this.course, p = this.plane; if (!c || !c.uGate) return 0;
    if (this.ringIdx >= c.rings.length) return 2 + (1e6 - this.finishT) / 1e6;
    const r = c.rings[this.ringIdx], d = Geo.dist(p.d.lat, p.d.lon, r.lat, r.lon);
    return c.uGate[this.ringIdx] - d / c.L;
  },
  place() {
    const me = this.progress(); let place = 1;
    for (const a of this.ai) { const v = a.done != null ? 2 + (1e6 - a.done) / 1e6 : a.u; if (v > me) place++; }
    return place;
  },
  finishCourse() {
    const key = `${this.mode}:${this.ap.ident}:${this.plane.def.id}`, best = store.get('best', {}), time = this.runT;
    this.finishT = time; const place = this.mode === 'race' ? this.place() : 0;
    if (this.mode === 'rings') Career.unlock('RING_MASTER'); else if (place === 1) { Career.unlock('RACE_WINNER'); Career.S.stats.wins++; }
    if (Mission.course(time, place)) return;
    Career.addXp(this.mode === 'race' ? [90, 60, 40, 20][place - 1] : 45, '');
    let html = `<div class="big">${fmtTime(time)}</div>`;
    if (this.mode === 'race') {
      html = `<div class="big">${['1st', '2nd', '3rd', '4th'][place - 1]} place</div><p style="text-align:center">Your time ${fmtTime(time)}</p>`;
      Sound.win();
      showResult(place === 1 ? 'You won the race!' : 'Race finished', html + this.raceTable(), { retry: true, fly: true });
    } else {
      const old = best[key];
      if (!old || time < old) { best[key] = time; store.set('best', best); }
      Sound.win();
      showResult('All rings done!', html + `<p style="text-align:center">${old ? (time < old ? 'New best time! Old best ' + fmtTime(old) : 'Best time ' + fmtTime(old)) : 'Your first run here.'}</p>`, { retry: true, fly: true });
    }
  },
  raceTable() {
    const rows = [{ name: 'You', t: this.finishT ?? null, v: this.progress() }, ...this.ai.map(a => ({ name: a.name, t: a.done, v: a.done != null ? 2 + (1e6 - a.done) / 1e6 : a.u }))].sort((a, b) => b.v - a.v);
    return '<div class="score">' + rows.map((r, i) => `<span>${i + 1}. ${r.name}</span><b>${r.t != null ? fmtTime(r.t) : 'still flying'}</b>`).join('') + '</div>';
  },

  // ---------- landing challenge ----------
  // points for a touchdown on any runway, in the direction the plane was going. null when it was not on a runway
  gradeTouchdown(ev) {
    const rw = ev.runway, fpm = -ev.vs * FPM; if (!rw) return null;
    const dir = Math.abs(wrap180(this.plane.d.hdg - rw.rw.hdg1)) < 90 ? 1 : -1, fromThr = dir * rw.along + rw.rw.len / 2;
    const parts = [40 * clamp(1 - (fpm - 100) / 600, 0, 1), 25 * clamp(1 - Math.abs(rw.cross) / (rw.rw.width * 0.4), 0, 1), fromThr < 0 ? 0 : 25 * clamp(1 - Math.abs(fromThr - 320) / 500, 0, 1), 10 * clamp(1 - Math.abs(ev.bank) / 10, 0, 1)];
    return { fpm, cross: rw.cross * dir, fromThr, bank: ev.bank, parts, total: Math.round(parts.reduce((a, b) => a + b, 0)), ap: rw.rw.ap, rw: rw.rw };
  },
  scoreTouchdown(ev, grade) {
    if (this.land && this.land.scored) return;
    const rw = ev.runway, end = this.end, d = this.plane.def;
    const fpm = -ev.vs * FPM;
    if (!rw || rw.rw !== end.rw) { this.land = { scored: true, off: true, fpm }; toast('You touched down off the runway!', 'warn'); return; }
    this.land = { scored: true, ...grade, stopT: 0 };
    toast(`Touchdown ${Math.round(fpm)} ft/min · now brake to a stop`, 'good');
  },
  updateLanding(dt) {
    const p = this.plane, L = this.land;
    const thr = Airports.threshold(this.end);
    const dd = Geo.dist(p.d.lat, p.d.lon, thr.lat, thr.lon);
    if (!L) { this.markers.push({ pos: Frame.fromGeo(thr.lat, thr.lon, thr.elev + 2, new THREE.Vector3()), label: `${this.end.id} ${fmtDist(dd)}`, color: '#7dff9a' }); return; }
    if (L.done) return;
    if (!p.onGround && p.airTime > 4) { this.land = null; toast('Go-around: try the landing again.'); return; }
    if (p.onGround && p.d.gs < 1.5) L.stopT += dt; else L.stopT = 0;
    const onRw = p.d.runway && p.d.runway.rw === this.end.rw;
    if (L.off || (p.onGround && !onRw && p.d.gs > 3)) {
      L.done = true; if (Mission.landScore(0, true)) return; showResult('Off the runway', '<p>You need to touch down and stop on the runway. Line up early and keep the centre line between your wheels.</p>', { retry: true });
      return;
    }
    if (L.stopT > 1.2) {
      L.done = true;
      const key = `landing:${this.ap.ident}:${this.end.id}:${p.def.id}`, best = store.get('best', {}), old = best[key];
      if (!old || L.total > old) { best[key] = L.total; store.set('best', best); }
      if (Mission.landScore(L.total, false)) return;
      const grade = L.total >= 90 ? 'A+' : L.total >= 80 ? 'A' : L.total >= 70 ? 'B' : L.total >= 55 ? 'C' : L.total >= 40 ? 'D' : 'E';
      const m = settings.units === 'metric';
      Sound.win();
      const stars = Math.max(0, Math.min(5, Math.round(L.total / 20)));
      showResult('Landed!', `<div class="grade"><span class="g">${grade}</span><div><div class="stars">${'★'.repeat(stars)}<i>${'★'.repeat(5 - stars)}</i></div><div class="pts">${L.total} / 100</div></div></div><div class="score">
        <span>Softness (${m ? (L.fpm / FPM).toFixed(1) + ' m/s' : Math.round(L.fpm) + ' ft/min'})</span><b>${Math.round(L.parts[0])} / 40</b>
        <span>Centre line (${Math.abs(L.cross).toFixed(1)} m ${L.cross > 0 ? 'right' : 'left'})</span><b>${Math.round(L.parts[1])} / 25</b>
        <span>Touchdown point (${Math.round(L.fromThr)} m past the threshold)</span><b>${Math.round(L.parts[2])} / 25</b>
        <span>Wings level (${Math.abs(L.bank).toFixed(1)}°)</span><b>${Math.round(L.parts[3])} / 10</b></div>
        <p style="text-align:center">${old ? (L.total > old ? 'New best! Old best ' + old : 'Best here: ' + old) : 'Your first landing here.'}</p>`, { retry: true, fly: true });
    }
  },
};

// ---------- courses: rings and gates placed over the real ground ----------
async function makeCourse(start, hdg, n, spacing, radius, aglMin, aglMax, grad) {
  const pts = []; let lat = start.lat, lon = start.lon, h = hdg, turn = 0;
  for (let i = 0; i < n; i++) {
    turn = turn * 0.5 + rand(-38, 38) * 0.6; if (i === 0) turn = 0;
    h = wrap360(h + turn);
    const q = Geo.dest(lat, lon, h, i === 0 ? spacing * 1.4 : spacing);
    pts.push({ lat: q.lat, lon: q.lon, plat: lat, plon: lon }); lat = q.lat; lon = q.lon;
  }
  const startGround = await Terrain.heightSoon(start.lat, start.lon, 11);
  const ground = await Promise.all(pts.map(async p => {
    const hs = await Promise.all([[p.lat, p.lon], [(p.lat + p.plat) / 2, (p.lon + p.plon) / 2], [p.lat * 0.75 + p.plat * 0.25, p.lon * 0.75 + p.plon * 0.25]].map(([a, b]) => Terrain.heightSoon(a, b, 11)));
    return Math.max(...hs);
  }));
  const alts = ground.map(gh => gh + rand(aglMin, aglMax));
  alts[0] = Math.max(alts[0], startGround + aglMin);
  for (let i = 1; i < n; i++) alts[i] = clamp(alts[i], alts[i - 1] - spacing * grad, alts[i - 1] + spacing * grad);
  for (let i = 0; i < n; i++) alts[i] = Math.max(alts[i], ground[i] + aglMin);
  for (let i = n - 2; i >= 0; i--) alts[i] = Math.max(alts[i], alts[i + 1] - spacing * grad);
  const rings = pts.map((p, i) => {
    const inb = Geo.bearing(p.plat, p.plon, p.lat, p.lon), out = i < n - 1 ? Geo.bearing(p.lat, p.lon, pts[i + 1].lat, pts[i + 1].lon) : inb;
    const hd = wrap360(inb + wrap180(out - inb) / 2);
    const m = geoMatrix(p.lat, p.lon, alts[i], hd), e = m.elements;
    return { lat: p.lat, lon: p.lon, alt: alts[i], hdg: hd, radius, ecef: Geo.ecef(p.lat, p.lon, alts[i]), normal: [-e[8], -e[9], -e[10]], matrix: m };
  });
  return { rings, startEcef: Geo.ecef(start.lat, start.lon, Math.max(alts[0], startGround + aglMin + 50)), startGround };
}
function buildCourseMeshes(c, race) {
  const g = new THREE.Group(); g.name = 'course';
  const mk = (color, opacity) => new THREE.MeshBasicMaterial({ color, transparent: true, opacity, fog: false, depthWrite: false });
  c.nextMat = mk(0xffc400, 0.95); c.soonMat = mk(0xff7a00, 0.6); c.laterMat = mk(0x4aa8ff, 0.35); c.passMat = mk(0x40ff70, 0.25);
  for (const r of c.rings) {
    const geo = race ? new THREE.TorusGeometry(r.radius, r.radius * 0.06, 8, 48) : new THREE.TorusGeometry(r.radius, r.radius * 0.1, 10, 40);
    const mesh = new THREE.Mesh(geo, c.laterMat); mesh.matrixAutoUpdate = false; mesh.matrix.copy(r.matrix); mesh.renderOrder = 5;
    g.add(mesh); r.mesh = mesh;
  }
  earth.add(g); c.group = g;
}
Events.on('rebase', xf => {
  const p = Game.plane; if (!p) return;
  xf.point(p.pos); xf.dir(p.vel); xf.quat(p.quat);
  if (Game.prev) xf.point(Game.prev);
  xf.point(camera.position); xf.quat(camera.quaternion); xf.quat(Cam.cq);
  if (Cam.fly && !Cam.fly.rw) xf.point(Cam.fly.P);
  if (Game.fx) xf.point(Game.fx.group.position);
  p._lastHdg = null;
});
const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
