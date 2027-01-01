// ===== Career: missions, XP and ranks, the logbook, achievements and the daily challenge =====
// The missions, ranks and achievements are in src/career.txt, which the Windows and Linux program reads too.
const CAREER = (() => {
  const c = { ranks: [], chapters: [], missions: [], awards: [], daily: {} };
  for (const line of $('careerData').textContent.split('\n')) {
    if (!line.trim() || line[0] === '#') continue;
    const f = line.trim().split(';');
    if (f[0] === 'rank') c.ranks.push({ xp: +f[1], name: f[2] });
    else if (f[0] === 'chapter') c.chapters.push({ n: +f[1], name: f[2], text: f[3] });
    else if (f[0] === 'award') c.awards.push({ id: f[1], title: f[2], text: f[3] });
    else if (f[0] === 'daily') c.daily[f[1]] = f[2].split(',');
    else if (f[0] === 'mission') c.missions.push({
      id: f[1], chapter: +f[2], title: f[3], kind: f[4], plane: f[5], airport: f[6], runway: f[7], dest: f[8], time: +f[9], weather: f[10], wind: f[11],
      goal: +f[12], xp: +f[13], points: f[14] ? f[14].split('|').map(p => { const q = p.split(','); return { name: q[0], lat: +q[1], lon: +q[2], ft: +(q[3] || 0) }; }) : [], text: f[15],
    });
  }
  return c;
})();
const KIND_NAMES = { climb: 'Take-off', circuit: 'Circuit', land: 'Landing', route: 'Flight', rings: 'Rings', race: 'Race', glide: 'Engine out', tour: 'Sightseeing', drop: 'Supply drop' };

const Career = (() => {
  const blank = () => ({ xp: 0, stars: {}, awards: {}, log: [], daily: {}, flown: [], airports: [], countries: [], stats: { flights: 0, landings: 0, seconds: 0, metres: 0, best: 0, soft: 0, crashes: 0, drops: 0, wins: 0 } });
  const S = blank(), saved = store.get('career', null);
  if (saved) for (const k in S) if (saved[k] != null) S[k] = k === 'stats' ? { ...S.stats, ...saved.stats } : saved[k];
  let saveAt = 0;
  const save = () => { clearTimeout(saveAt); saveAt = setTimeout(() => store.set('career', S), 200); };
  addEventListener('pagehide', () => store.set('career', S));

  const rankOf = xp => { let i = 0; while (i < CAREER.ranks.length - 1 && xp >= CAREER.ranks[i + 1].xp) i++; return i; };
  function rank() {
    const i = rankOf(S.xp), r = CAREER.ranks[i], n = CAREER.ranks[i + 1];
    return { i, name: r.name, next: n || null, frac: n ? (S.xp - r.xp) / (n.xp - r.xp) : 1 };
  }
  function addXp(n, why) {
    n = Math.round(n); if (n <= 0) return 0;
    const before = rankOf(S.xp); S.xp += n; save();
    Notice.xp(n, why);
    const after = rankOf(S.xp);
    if (after > before) { Notice.card('rank', 'Promoted!', CAREER.ranks[after].name, 'You are now ' + CAREER.ranks[after].name + '.'); if (after >= 5) unlock('CAPTAIN'); }
    return n;
  }
  function unlock(id) {
    if (S.awards[id]) return;
    const a = CAREER.awards.find(x => x.id === id); if (!a) return;
    S.awards[id] = new Date().toISOString().slice(0, 10); save();
    Notice.card('award', 'Achievement', a.title, a.text);
    addXp(25, '');
  }
  const has = id => !!S.awards[id];

  // ---- this flight ----
  const F = { on: false };
  function newFlight() {
    Object.assign(F, { on: true, plane: Game.plane.def.id, from: Game.ap, air: 0, dist: 0, top: 0, airborne: false, rolled: false, left: false, grade: null, stopT: 0, loop: 0, loopInv: false, roll: 0, inv: 0, low: 0, done: false, crashed: false, landed: 0 });
  }
  function log(extra) {
    S.log.unshift({ d: new Date().toISOString().slice(0, 10), p: F.plane, f: F.from.ident, s: Math.round(F.air), m: Math.round(F.dist), ...extra });
    if (S.log.length > 200) S.log.length = 200;
    S.stats.flights++; S.stats.seconds += F.air; S.stats.metres += F.dist; save();
  }
  // every frame of the flight (dt is flight time)
  function tick(dt) {
    const p = Game.plane; if (!F.on || !p || p.crashed) return;
    const d = p.d, up = !p.onGround; if (!up) F.rolled = true;
    if (up && d.agl > 15 && d.gs > 25 && !F.airborne) {
      F.airborne = true; F.grade = null; if (F.rolled) unlock('FIRST_FLIGHT'); // a start in the air is no take-off
      if (F.rolled && !S.flown.includes(F.plane)) { S.flown.push(F.plane); save(); }
      if (PLANES.every(q => S.flown.includes(q.id))) unlock('ALL_AIRCRAFT');
    }
    if (F.airborne) {
      F.air += dt; F.dist += d.gs * dt; F.top = Math.max(F.top, d.alt);
      if (F.dist > 100e3) unlock('LONG_HAUL');
      if (d.alt * FT > 30000) unlock('HIGH_FLYER');
      if (d.mach >= 0.8) unlock('NEARLY_MACH');
    }
    // aerobatics: how far round it has pitched or rolled without stopping
    if (up && d.agl > 5) {
      const pr = p.omega.x * RAD, rr = -p.omega.z * RAD, inverted = Math.abs(d.bank) > 120;
      if (Math.abs(pr) < 6 || pr * F.loop < 0) { F.loop = pr; F.loopInv = false; } else { F.loop += pr * dt; if (inverted) F.loopInv = true; if (Math.abs(F.loop) > 345 && F.loopInv) { unlock('LOOPER'); F.loop = 0; } }
      if (Math.abs(rr) < 15 || rr * F.roll < 0) F.roll = rr * 0.01; else { F.roll += rr * dt; if (Math.abs(F.roll) > 1080) { unlock('BARREL'); F.roll = 0; } }
      F.inv = Math.abs(d.bank) > 150 ? F.inv + dt : 0; if (F.inv > 10) unlock('UPSIDE_DOWN');
      F.low = d.agl < 30.5 && d.ias * KT > 100 ? F.low + dt : 0; if (F.low > 20) unlock('TREETOPS');
      if (Life.balloonNear(p.pos) < 120) unlock('BALLOONIST');
    } else { F.loop = F.roll = F.inv = F.low = 0; }
    // stopped after a landing: into the logbook
    if (F.airborne && p.onGround && F.grade) {
      F.stopT = d.gs < 1.5 ? F.stopT + dt : 0;
      if (F.stopT > 1.2) arrived();
    }
  }
  function touchdown(ev, grade) {
    if (!F.on || !F.airborne) return;
    const p = Game.plane;
    if (F.grade && p.t - F.gradeT < 6) return; // a bounce: the first touch counts
    F.grade = grade || { off: true, fpm: -ev.vs * FPM, total: 0 }; F.gradeT = p.t; F.stopT = 0;
    const g = F.grade;
    if (g.fpm < 150) unlock('SMOOTH_LANDING');
    if (g.fpm < 60) unlock('GREASER');
    if (Env.sunEl < -4) unlock('NIGHT_LANDING');
    if (!g.off && Math.abs(g.cross) < 3 && g.fromThr > 0) unlock('ON_THE_LINE');
  }
  function arrived() {
    const g = F.grade, p = Game.plane, ap = g.ap || null;
    F.airborne = false; F.landed++; S.stats.landings++;
    if (ap) {
      if (!S.airports.includes(ap.ident)) S.airports.push(ap.ident);
      if (!S.countries.includes(ap.cc)) S.countries.push(ap.cc);
      if (S.airports.length >= 5) unlock('AIRPORT_HOPPER');
      if (S.countries.length >= 5) unlock('PASSPORT');
      if (g.total >= 95) unlock('FULL_MARKS');
      if (Env.weather === 'storm') unlock('STORM_PILOT');
      if (Env.weather === 'snow') unlock('SNOW_BOOTS');
      if (!p.engineOn || p.fail.engine || p.fuel <= 0) unlock('DEAD_STICK');
      S.stats.best = Math.max(S.stats.best, g.total); S.stats.soft = S.stats.soft ? Math.min(S.stats.soft, Math.round(g.fpm)) : Math.round(g.fpm);
    }
    log({ t: ap ? ap.ident : '', v: Math.round(g.fpm), g: g.total, k: Game.setup.mission ? 'mission' : Game.mode });
    // XP for the landing and the way there
    if (ap && (F.air > 25 || Game.mode === 'landing')) addXp(5 + g.total * 0.25 + Math.min(F.dist / 2000, 150), 'Landing');
    if (p.fuel < 0.98 && !p.fail.engine) { p.fuel = 1; toast('The fuel truck has filled your tanks.', 'good'); }
    Mission.arrived(ap, g);
    F.air = 0; F.dist = 0; F.from = ap || F.from; F.grade = null;
  }
  function crashed() { if (!F.on || F.crashed) return; F.crashed = true; S.stats.crashes++; if (F.airborne) log({ t: '', x: 1, k: Game.setup.mission ? 'mission' : Game.mode }); F.airborne = false; save(); Mission.crashed(); }
  function closeFlight() { // left in the air: still counts as flying time
    if (F.on && F.airborne && F.air > 20) log({ t: '', k: Game.setup && Game.setup.mission ? 'mission' : Game.mode });
    F.on = false;
  }

  // ---- the daily challenge: the same for everybody on that day, on the web and in the program ----
  function daily(date = new Date()) {
    const key = date.toISOString().slice(0, 10), seed = +key.replace(/-/g, ''), r = n => hash2(seed, n), pick = (list, n) => list[Math.min(list.length - 1, Math.floor(r(n) * list.length))];
    const kind = pick(['land', 'rings', 'race', 'circuit'], 1), plane = pick(kind === 'rings' || kind === 'race' ? ['trainer', 'aero', 'aero', 'bizjet'] : ['trainer', 'aero', 'bizjet', 'liner'], 2);
    const big = plane === 'bizjet' || plane === 'liner', airport = pick(big ? CAREER.daily.long : CAREER.daily.any, 3);
    const weather = pick(['clear', 'few', 'scattered', 'overcast', 'rain', 'snow', 'fog', 'storm', 'dust'], 4), wind = pick(['calm', 'light', 'moderate', 'strong', 'gusty'], 5), time = 5 + Math.floor(r(6) * 34) / 2;
    return {
      id: 'daily:' + key, key, daily: true, chapter: 0, title: 'Daily challenge', kind, plane, airport, runway: '', dest: '', time: time % 24, weather, wind, points: [],
      goal: kind === 'land' ? 50 : kind === 'circuit' ? 45 : kind === 'race' ? 3 : plane === 'trainer' ? 230 : 185, xp: 150, text: '',
    };
  }
  const dailyDone = key => S.daily[key] || 0;

  function finishMission(m, stars, detail) {
    const old = m.daily ? dailyDone(m.key) : S.stars[m.id] || 0, part = n => n ? m.xp * (0.6 + 0.2 * (n - 1)) : 0;
    const gain = stars > old ? part(stars) - part(old) : m.xp * 0.1;
    if (m.daily) { S.daily[m.key] = Math.max(old, stars); if (Object.keys(S.daily).length >= 3) unlock('DAILY_PILOT'); }
    else {
      S.stars[m.id] = Math.max(old, stars);
      if (CAREER.missions.filter(x => x.chapter === 1).every(x => S.stars[x.id])) unlock('GRADUATE');
      if (CAREER.missions.every(x => S.stars[x.id])) unlock('FULL_LOGBOOK');
    }
    save();
    return addXp(gain, 'Mission');
  }
  const totalStars = () => CAREER.missions.reduce((t, m) => t + (S.stars[m.id] || 0), 0);
  return { S, save, rank, addXp, unlock, has, tick, touchdown, crashed, closeFlight, newFlight, daily, dailyDone, finishMission, totalStars, flight: F, reset() { Object.assign(S, blank()); save(); } };
})();

// ---- the mission in progress ----
const Mission = {
  cur: null, over: false, idx: 0, crates: [], left: 0, dropDist: [], t: 0, group: null, away: false,
  setupFor(m) {
    const mode = m.kind === 'rings' ? 'rings' : m.kind === 'race' ? 'race' : m.kind === 'land' ? 'landing' : 'free';
    return { mode, plane: m.plane, airport: m.airport, runway: m.runway, start: m.kind === 'glide' ? 'glide' : 'runway', dest: m.dest, time: m.time, weather: m.weather, wind: m.wind, livery: setup.livery, mission: m };
  },
  play(m) { closeOverlays(); Sound.init(); Game.start(this.setupFor(m)).catch(err => { console.error(err); toMenu(); }); },
  begin() {
    this.clear(); const m = this.cur = Game.setup.mission || null; this.over = false; this.idx = 0; this.t = 0; this.dropDist = []; this.left = 6; this.away = false; this.points = [];
    if (!m) return;
    this.group = new THREE.Group(); earth.add(this.group);
    for (const p of m.points) { // tall see-through beams mark the places
      const g = Terrain.heightAt(p.lat, p.lon).h, tour = m.kind === 'tour';
      const mat = new THREE.MeshBasicMaterial({ color: tour ? 0xffc400 : 0x4dff88, transparent: true, opacity: 0.35, side: THREE.DoubleSide, depthWrite: false, fog: false });
      const beam = new THREE.Mesh(tour ? new THREE.TorusGeometry(260, 14, 8, 48).rotateX(Math.PI / 2) : new THREE.CylinderGeometry(m.goal * 0.25, m.goal * 0.25, 600, 40, 1, true).translate(0, 300, 0), mat);
      beam.matrixAutoUpdate = false; geoMatrix(p.lat, p.lon, g + (tour ? p.ft / FT : 0), 0, beam.matrix); beam.renderOrder = 5; this.group.add(beam);
      this.points.push({ ...p, beam, mat, g, done: false, ecef: Geo.ecef(p.lat, p.lon, g + (tour ? p.ft / FT : 20)) });
    }
    const how = {
      climb: `Climb ${fmtAlt(m.goal / FT)} above the airport.`, circuit: 'Take off, fly a circuit and land back here.', land: 'Land and brake to a stop on the runway.', route: `Fly to ${m.dest}, land and stop there.`,
      rings: 'Fly through all the rings.', race: 'Beat the computer pilots.', glide: 'The engine is dead. Glide down and land on the runway.', tour: 'Fly past every sight, through the yellow circles.', drop: 'Fly low over each green beam and press X to drop a crate.',
    }[m.kind];
    toast(`${m.title}: ${how}`, 'good', 9000);
    if (m.kind === 'glide') { const p = Game.plane; p.engineOn = false; p.fail.engine = true; }
  },
  clear() {
    if (this.group) { earth.remove(this.group); this.group.traverse(o => { o.geometry?.dispose(); o.material?.dispose(); }); this.group = null; }
    for (const c of this.crates) scene.remove(c.mesh); this.crates = []; this.cur = null;
  },
  text() { // the line at the top of the screen
    const m = this.cur, p = Game.plane; if (!m || this.over) return '';
    if (m.kind === 'climb') return `Climb: ${fmtAlt(Math.max(0, p.d.alt - Game.ap.elev))} of ${fmtAlt(m.goal / FT)}`;
    if (m.kind === 'circuit') return this.away ? `Now land at ${m.airport}` : 'Take off and fly around the airport';
    if (m.kind === 'glide') return `Glide down to ${m.airport} · ${fmtAlt(p.d.agl)} left`;
    if (m.kind === 'tour') return `Sight ${Math.min(this.points.filter(q => q.done).length + 1, this.points.length)} of ${this.points.length} · ${fmtTime(this.t).slice(0, -3)}`;
    if (m.kind === 'drop') return `Crates delivered: ${this.points.filter(q => q.done).length} of ${this.points.length} · ${this.left} on board (X)`;
    return '';
  },
  drop() {
    const p = Game.plane, m = this.cur;
    if (p.onGround) return toast('Take off before you drop anything.');
    if (m && m.kind === 'drop') { if (this.left <= 0) return toast('No crates left.', 'warn'); this.left--; }
    else if (this.crates.length > 8) return;
    const mesh = Life.crate(); mesh.position.copy(p.pos).add(TMPV.set(0, -1.2, 0).applyQuaternion(p.quat)); scene.add(mesh);
    this.crates.push({ mesh, v: p.vel.clone(), t: 0, down: false }); Sound.click(); Career.S.stats.drops++;
  },
  update(dt) {
    this.t += dt; this.updateCrates(dt);
    const m = this.cur, p = Game.plane; if (!m || this.over || p.crashed) return;
    const field = Game.ap, far = Geo.dist(p.d.lat, p.d.lon, field.lat, field.lon);
    if (m.kind === 'climb' && (p.d.alt - field.elev) * FT >= m.goal) {
      const rate = p.def.id === 'liner' ? 2200 : p.def.engine === 'jet' ? 3500 : 650, par = 45 + m.goal / rate * 60;
      this.win(this.t < par * 1.15 ? 3 : this.t < par * 1.5 ? 2 : 1, `Time ${fmtTime(this.t)}`);
    }
    if (m.kind === 'circuit' && !this.away && !p.onGround && far > 1800) { this.away = true; toast('Good. Now turn back, line up and land.', 'good', 5000); }
    if (m.kind === 'tour' || m.kind === 'drop') {
      const next = this.points.find(q => !q.done);
      for (const q of this.points) {
        if (q.done) continue;
        const pos = Frame.fromEcef(q.ecef, new THREE.Vector3()), dist = pos.distanceTo(p.pos);
        if (q === next) Game.markers.push({ pos, label: `${q.name} ${fmtDist(dist)}`, color: m.kind === 'tour' ? '#ffd23f' : '#7dff9a' });
        q.mat.opacity = q === next ? 0.5 : 0.22;
        if (m.kind === 'tour' && Math.hypot(pos.x - p.pos.x, pos.z - p.pos.z) < 420 && Math.abs(pos.y - p.pos.y) < 420) { q.done = true; q.beam.visible = false; Sound.chime(); toast(q.name + ' ✓', 'good'); }
      }
      if (m.kind === 'tour' && this.points.every(q => q.done)) {
        let L = 0, a = field; for (const q of this.points) { L += Geo.dist(a.lat, a.lon, q.lat, q.lon); a = q; }
        const par = 70 + L / (p.def.vcruise * 0.75 / KT); Career.unlock('TOUR_GUIDE');
        this.win(this.t < par * 1.2 ? 3 : this.t < par * 1.7 ? 2 : 1, `Time ${fmtTime(this.t)}`);
      }
      if (m.kind === 'drop' && !next) {
        const avg = this.dropDist.reduce((a, b) => a + b, 0) / this.dropDist.length;
        this.win(avg < m.goal * 0.25 ? 3 : avg < m.goal * 0.55 ? 2 : 1, `Average distance ${Math.round(avg)} m`);
      } else if (m.kind === 'drop' && this.left <= 0 && !this.crates.some(c => !c.down)) this.lose('You ran out of crates.');
    }
    if (m.kind === 'glide' && p.onGround && p.d.gs < 1 && !Career.flight.grade && this.t > 10) this.lose('You came down outside the airport.');
  },
  updateCrates(dt) {
    for (const c of this.crates) {
      if (c.down) continue; c.t += dt;
      const open = smooth(1, 2.2, c.t); // the parachute opens after a second or two
      const w = windAt(0, 100, c.t); c.v.y -= G * dt; const k = 0.02 + open * 1.3;
      c.v.x += (w.x - c.v.x) * Math.min(1, k * dt * 1.4); c.v.z += (w.z - c.v.z) * Math.min(1, k * dt * 1.4); c.v.y += (-6 - c.v.y) * Math.min(1, (0.05 + open * 2.5) * dt);
      c.mesh.position.addScaledVector(c.v, dt); c.mesh.userData.chute.scale.setScalar(Math.max(0.01, open)); c.mesh.rotation.y += dt * 0.4;
      const g = Frame.toGeo(c.mesh.position), gh = Terrain.heightAt(g.lat, g.lon).h;
      if (g.h <= gh + 0.6) {
        c.mesh.position.y += gh + 0.6 - g.h; c.down = true; c.mesh.userData.chute.visible = false;
        const m = this.cur; if (!m || m.kind !== 'drop' || this.over) continue;
        let best = null, bd = 1e9; for (const q of this.points) { const dd = Geo.dist(g.lat, g.lon, q.lat, q.lon); if (!q.done && dd < bd) { bd = dd; best = q; } }
        if (best && bd <= m.goal) { best.done = true; best.beam.visible = false; this.dropDist.push(bd); Sound.chime(); toast(`${best.name}: ${Math.round(bd)} m from the marker!`, 'good', 5000); if (bd < 40) Career.unlock('SPECIAL_DELIVERY'); }
        else toast(`Missed by ${fmtDist(bd)}. Try again.`, 'warn', 5000);
      }
    }
  },
  // stopped after a landing
  arrived(ap, g) {
    const m = this.cur; if (!m || this.over) return;
    if (m.kind === 'land') return; // the landing challenge reports its own score
    const byScore = goal => g.total >= Math.min(92, goal + 40) ? 3 : g.total >= goal + 20 ? 2 : 1;
    if (m.kind === 'circuit' && this.away && ap && ap.ident === m.airport) { if (g.total >= m.goal) this.win(byScore(m.goal), `Landing ${g.total} / 100`); else this.lose(`The landing scored ${g.total}. This mission needs ${m.goal}.`); }
    if (m.kind === 'glide') { if (ap) this.win(byScore(30), `Landing ${g.total} / 100`); else this.lose('You came down off the runway.'); }
    if (m.kind === 'route') { if (ap && ap.ident === m.dest) this.win(g.total >= 80 ? 3 : g.total >= 55 ? 2 : 1, `Landing ${g.total} / 100 · ${fmtTime(this.t)}`); else toast(`This is not ${m.dest} yet.`, 'warn'); }
  },
  landScore(total, off) { // from the landing challenge
    const m = this.cur; if (!m || this.over || m.kind !== 'land') return false;
    if (off || total < m.goal) this.lose(off ? 'You need to touch down and stop on the runway.' : `The landing scored ${total}. This mission needs ${m.goal}.`);
    else this.win(total >= Math.min(92, m.goal + 40) ? 3 : total >= m.goal + 20 ? 2 : 1, `Landing ${total} / 100`);
    return true;
  },
  course(time, place) {
    const m = this.cur; if (!m || this.over) return false;
    if (m.kind === 'rings') this.win(time <= m.goal ? 3 : time <= m.goal * 1.3 ? 2 : 1, `Time ${fmtTime(time)}`);
    else if (m.kind === 'race') { if (place <= m.goal) this.win(Math.max(1, 4 - place), `${['1st', '2nd', '3rd', '4th'][place - 1]} place · ${fmtTime(time)}`); else this.lose(`You came ${['1st', '2nd', '3rd', '4th'][place - 1]}. This mission needs ${['1st', '2nd', '3rd'][m.goal - 1]} place${m.goal > 1 ? ' or better' : ''}.`); }
    else return false;
    return true;
  },
  crashed() { this.over = !!this.cur || this.over; },
  win(stars, detail) {
    const m = this.cur; this.over = true; Sound.win(); Life.fireworks(Game.plane.pos);
    const xp = Career.finishMission(m, stars, detail), list = CAREER.missions, i = list.indexOf(m), nx = i >= 0 ? list[i + 1] : null;
    setTimeout(() => {
      if (Game.setup?.mission !== m || Game.state !== 'flying') return;
      showResult('Mission complete!', `<div class="medal"><div class="mstars">${[1, 2, 3].map(k => `<i class="${k <= stars ? 'on' : ''}">★</i>`).join('')}</div><b>${esc(m.title)}</b><span>${esc(detail)}</span><em>+${xp} XP</em></div>`, { retry: true, fly: true, next: nx });
    }, m.kind === 'climb' || m.kind === 'tour' || m.kind === 'drop' ? 1200 : 300);
  },
  lose(why) { const m = this.cur; this.over = true; Sound.warn(); setTimeout(() => { if (Game.setup?.mission === m && Game.state === 'flying') showResult('Mission not finished', `<p style="text-align:center">${esc(why)}</p>`, { retry: true, fly: true, kind: 'bad' }); }, 300); },
};

// ---- things that break, if the player wants that ----
const Failures = {
  next: 0,
  plan() { const k = settings.failures; this.next = k === 'off' ? Infinity : -Math.log(1 - Math.random()) * (k === 'often' ? 150 : 700) + 45; },
  update(dt) {
    const p = Game.plane; if (settings.failures === 'off' || Game.mode !== 'free' || Game.setup.mission || p.onGround) return;
    this.next -= dt; if (this.next > 0) return; this.plan();
    const f = p.fail, all = ['engine', 'flaps', 'ap', ...(p.def.gearRetract ? ['gear'] : [])].filter(k => !f[k]); if (!all.length) return;
    const k = all[Math.floor(Math.random() * all.length)]; f[k] = true; Sound.warn();
    if (k === 'engine') p.engineOn = false;
    if (k === 'ap') AP.disengage();
    toast({ engine: 'ENGINE FAILURE! Lower the nose, keep your speed and find a place to land.', flaps: 'The flaps are jammed where they are.', gear: 'The landing gear is jammed. Land gently!', ap: 'The autopilot has failed. Fly by hand.' }[k], 'warn', 9000);
  },
};
