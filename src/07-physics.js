// ===== Flight physics =====
const G = 9.80665;
function atmosphere(h) {
  h = Math.max(-500, h);
  if (h < 11000) { const T = 288.15 - 0.0065 * h; return { rho: 1.225 * Math.pow(T / 288.15, 4.2559), a: Math.sqrt(401.874 * T), T }; }
  return { rho: 0.36392 * Math.exp(-(h - 11000) / 6341.6), a: 295.07, T: 216.65 };
}
const V3 = () => new THREE.Vector3();
const X_AXIS = new THREE.Vector3(1, 0, 0), Y_AXIS = new THREE.Vector3(0, 1, 0), FWD = new THREE.Vector3(0, 0, -1);

class Aircraft {
  constructor(def, livery) {
    this.def = def;
    const { root, parts } = PlaneModel.build(def, livery);
    this.root = root; this.parts = parts; scene.add(root);
    this.pos = V3(); this.vel = V3(); this.quat = new THREE.Quaternion(); this.omega = V3();
    this.thr = 0; this.rpm = 0; this.n1 = 0; this.thrust = 0; this.engineOn = true; this.reverse = false;
    this.flapIdx = 0; this.flap = 0; this.gearCmd = 1; this.gear = 1; this.spoilerCmd = 0; this.spoiler = 0; this.autoSpoiler = false;
    this.trim = 0; this.brake = 0; this.park = false; this.lights = true; this.smoke = false; this.armed = def.hasSpoilers;
    this.ctl = { e: 0, a: 0, r: 0 };
    this.fuel = 1; this.fail = {}; // tanks 0..1, and what is broken (see Failures)
    this.kInd = 1 / (Math.PI * (def.b * def.b / def.S) * def.e);
    // How far the stick really moves the surfaces. The same stick would be far too violent at speed, so (like a
    // flight-control computer or an aileron limiter) full back stick tops out near the plane's g limit, and full
    // sideways stick at its roll rate. Slow, in the landing and take-off speeds, you get the whole stick.
    this.kStickE = Math.abs(def.Cma) * (0.9 * def.gLimit - 1) * def.mass * G / (def.Cmde * def.CLa * def.S);
    this.kStickA = (def.rollRate || 60) * DEG / (def.Clda / -def.Clp * 2 / def.b);
    const n = def.nose, m = def.main, a = Math.abs(m[2]), b = Math.abs(n[2]), W = def.mass * G;
    const mk = (r, load, nose, main) => ({ r: new THREE.Vector3(...r), load, nose, main, k: load / def.compress, c: 2 * 0.75 * Math.sqrt((load / def.compress) * load / G), m: load / G, gy: -1e9, water: false, hit: false });
    this.wheels = [mk(n, W * a / (a + b), true, false), mk(m, W * b / (2 * (a + b)), false, true), mk([-m[0], m[1], m[2]], W * b / (2 * (a + b)), false, true)];
    const M = def.model, R = M.rad, tipY = M.wingY + Math.tan(M.dihedral * DEG) * M.span / 2, tipZ = M.wingZ - M.cr * 0.3 + M.sweep + M.ct * 0.3;
    const pts = [[0, 0, -M.len / 2 - 0.2], [0, -R, -M.len * 0.3], [0, -R, 0], [0, -R * 0.75, M.len * 0.35], [0, R * 0.5 + M.fin, M.tailZ], [M.span / 2, tipY, tipZ], [-M.span / 2, tipY, tipZ], [M.hspan / 2, R * 0.3, M.tailZ]];
    if (M.engine === 'wing') pts.push([M.span * 0.17, M.wingY - R * 0.55 - R * 0.48, M.wingZ - M.cr * 0.55], [-M.span * 0.17, M.wingY - R * 0.55 - R * 0.48, M.wingZ - M.cr * 0.55]);
    this.hard = pts.map(p => ({ r: new THREE.Vector3(...p), gy: -1e9, water: false }));
    this.crashed = null; this.onGround = true; this.airTime = 0; this.groundTime = 0; this.events = [];
    this.t = 0; this.stall = 0; this.buffet = 0; this.stallWarn = false; this.overstress = 0;
    // read-outs for the instruments and the game
    this.d = { ias: 0, tas: 0, gs: 0, alt: 0, agl: 0, vs: 0, hdg: 0, pitch: 0, bank: 0, aoa: 0, slip: 0, turn: 0, g: 1, mach: 0, lat: 0, lon: 0, groundH: 0, water: false, track: 0 };
    this._f = V3(); this._u = V3(); this._r = V3(); this._lastHdg = null;
  }
  dispose() { scene.remove(this.root); PlaneModel.dispose(this.root); PlaneFX.clear(); }

  // ground height under every point that can touch it (done once per frame)
  sense() {
    const g = this.d, P = this._f, geo = { lat: 0, lon: 0, h: 0 }, th = { h: 0, water: false };
    Frame.toGeo(this.pos, geo);
    this._y0 = this.pos.y;
    g.lat = geo.lat; g.lon = geo.lon; g.alt = geo.h;
    const rwy = AirportScene.runwayAt(geo.lat, geo.lon);
    if (rwy) { g.groundH = rwy.elev; g.water = false; } else { Terrain.heightAt(geo.lat, geo.lon, th); g.groundH = th.h; g.water = th.water; }
    g.agl = g.alt - g.groundH;
    g.runway = rwy;
    const near = g.agl < this.def.model.span + 60;
    for (const c of [...this.wheels, ...this.hard]) {
      if (!near) { c.gy = -1e9; continue; }
      P.copy(c.r).applyQuaternion(this.quat).add(this.pos);
      Frame.toGeo(P, geo);
      const r = AirportScene.runwayAt(geo.lat, geo.lon);
      let h, w = false;
      if (r) h = r.elev; else { Terrain.heightAt(geo.lat, geo.lon, th); h = th.h; w = th.water; }
      c.gy = P.y - (geo.h - h); c.water = w; c.onRunway = !!r;
    }
  }

  simulate(frameDt, inp) {
    if (this.crashed) return;
    this.sense();
    const steps = Math.min(48, Math.max(1, Math.ceil(frameDt / (1 / 240))));
    const dt = frameDt / steps;
    for (let i = 0; i < steps && !this.crashed; i++) this.step(dt, inp);
    this.readouts(frameDt);
  }

  step(dt, inp) {
    const d = this.def, q = this.quat, t = this.t += dt;
    const approach = (v, target, rate) => v + clamp(target - v, -rate * dt, rate * dt);
    // control surfaces, flaps, gear, spoilers move at their own speeds
    this.ctl.e = approach(this.ctl.e, clamp(inp.e, -1, 1), 5);
    this.ctl.a = approach(this.ctl.a, clamp(inp.a, -1, 1), 6);
    this.ctl.r = approach(this.ctl.r, clamp(inp.r, -1, 1), 4);
    if (!this.fail.flaps) this.flap = approach(this.flap, d.flaps[this.flapIdx], d.flapRate);
    if (d.gearRetract && !this.fail.gear) this.gear = approach(this.gear, this.gearCmd, 1 / 7);
    const spl = Math.max(this.spoilerCmd, this.autoSpoiler ? 1 : 0);
    this.spoiler = approach(this.spoiler, spl, 1.5);
    const alt = this.d.alt + (this.pos.y - (this._y0 ?? this.pos.y));
    const atm = atmosphere(alt), rho = atm.rho;
    const wind = windAt(alt, this.d.agl, t);
    const vAir = this._u.copy(this.vel).sub(wind);
    const qi = TMPQ.copy(q).invert();
    const vb = vAir.applyQuaternion(qi);
    const V = vb.length(), M = V / atm.a;
    // engine
    this.engine(dt, rho, V, M);
    const F = TMPF.set(0, 0, 0), Mo = TMPM.set(0, 0, 0);
    let alpha = 0, beta = 0, stallBlend = 0, CL = 0;
    if (V > 0.3) {
      alpha = Math.atan2(-vb.y, -vb.z); beta = Math.asin(clamp(vb.x / V, -1, 1));
      const qbar = 0.5 * rho * V * V, S = d.S, flapF = this.flap / d.flapMax;
      const cl0 = d.CL0 + d.flapCL * flapF, clmax = d.CLmax + d.flapCL * flapF * 0.85;
      const aS = (clmax - cl0) / d.CLa, aN = -(clmax * 0.75 + cl0) / d.CLa;
      const flat = 1.1 * Math.sin(2 * alpha);
      if (alpha > aS) { const k = alpha - aS; stallBlend = smooth(0, 7 * DEG, k); CL = lerp(clmax - k * 2, flat, stallBlend); }
      else if (alpha < aN) { const k = aN - alpha; stallBlend = smooth(0, 7 * DEG, k); CL = lerp(-clmax * 0.75 + k * 2, flat, stallBlend); }
      else CL = cl0 + d.CLa * alpha;
      this.stall = stallBlend; this.aS = aS;
      CL *= 1 - 0.45 * this.spoiler;
      const ge = this.d.agl < d.b ? 1 - Math.max(0, this.d.agl) / d.b : 0;
      CL *= 1 + 0.07 * ge;
      let CD = d.CD0 + this.kInd * Math.min(CL * CL, clmax * clmax) * (1 - 0.45 * ge) + d.flapCD * flapF + d.gearCD * this.gear + d.spoilerCD * this.spoiler
        + stallBlend * 1.2 * Math.sin(alpha) ** 2 + 0.25 * Math.sin(beta) ** 2;
      if (M > d.mcrit) CD += 14 * (M - d.mcrit) ** 2;
      const CY = d.CYb * beta;
      const dir = TMPD.copy(vb).divideScalar(V);
      const lift = TMPL.crossVectors(X_AXIS, dir).normalize();
      F.addScaledVector(lift, qbar * S * CL).addScaledVector(dir, -qbar * S * CD).addScaledVector(X_AXIS, qbar * S * CY);
      // moments (x: pitch up, -y: yaw right, -z: roll right)
      const Vd = Math.max(V, 14), p = -this.omega.z, qq = this.omega.x, r = -this.omega.y;
      const ph = p * d.b / (2 * Vd), qh = qq * d.c / (2 * Vd), rh = r * d.b / (2 * Vd), eff = 1 - 0.45 * stallBlend;
      const ac = clamp(alpha, -1.2, 1.2);
      // the nose drops when the wing stalls, and the air over it shakes just before
      const buffet = this.onGround ? 0 : smooth(aS - 3 * DEG, aS + 1 * DEG, alpha) * smooth(8, 22, V) * (1 - 0.6 * stallBlend);
      this.buffet = buffet;
      const Cm = d.Cm0 + d.Cma * ac + d.Cmde * this.ctl.e * eff + d.Cmq * qh + d.Cmtrim * this.trim + d.flapCm * flapF - 0.14 * Math.abs(d.Cma) * stallBlend
        + buffet * 0.012 * (vnoise(t * 17, 2.3) - 0.5) * 2;
      let Cl = d.Clb * beta + d.Clda * this.ctl.a * eff + d.Clp * ph * (1 - 0.6 * stallBlend) + d.Clr * rh;
      const Cn = d.Cnb * beta + d.Cndr * this.ctl.r + d.Cnr * rh + d.Cnda * this.ctl.a + d.Cnp * ph;
      if (stallBlend > 0.02) Cl += stallBlend * 0.05 * (vnoise(t * 0.9, 7.7) - 0.5) * 2;
      Cl += buffet * 0.008 * (vnoise(t * 13, 9.1) - 0.5) * 2;
      Mo.x += qbar * S * d.c * Cm; Mo.y -= qbar * S * d.b * Cn; Mo.z -= qbar * S * d.b * Cl;
      this.qbar = qbar;
    } else { this.stall = 0; this.qbar = 0; this.buffet = 0; }
    this.alpha = alpha; this.beta = beta;
    // propeller: its torque rolls the plane left and its slipstream swirls it left, most at full power and low speed
    if (d.engine === 'prop' && this.engineOn && this.thrust > 0) {
      const k = clamp(this.thrust / d.staticThrust, 0, 1.2) * (1 - smooth(25, 65, V)), sc = Math.sqrt(d.power / 100e3);
      Mo.y += d.I[1] * 0.07 * sc * k; Mo.z += d.I[2] * 0.05 * sc * k;
    }
    F.z -= (this.reverse && !this.onGround ? 0 : 1) * this.thrust;
    const gAero = F.y / (d.mass * G); // load on the wings only (for overstress)
    // to the world frame, plus gravity and the ground
    F.applyQuaternion(q);
    F.y -= d.mass * G;
    this.ground(dt, F, Mo);
    if (this.crashed) return;
    // every force but gravity, as the pilot feels it (for g and the slip ball)
    this.specific = this.specific || V3();
    this.specific.copy(F); this.specific.y += d.mass * G;
    this.specific.divideScalar(d.mass).applyQuaternion(TMPQ.copy(q).invert());
    this.vel.addScaledVector(F, dt / d.mass);
    this.pos.addScaledVector(this.vel, dt);
    // rotation (body rates)
    const [Ix, Iy, Iz] = d.I, w = this.omega;
    const gx = w.y * Iz * w.z - w.z * Iy * w.y, gy = w.z * Ix * w.x - w.x * Iz * w.z, gz = w.x * Iy * w.y - w.y * Ix * w.x;
    w.x += dt * (Mo.x - gx) / Ix; w.y += dt * (Mo.y - gy) / Iy; w.z += dt * (Mo.z - gz) / Iz;
    w.clampScalar(-8, 8);
    const wl = w.length();
    if (wl > 1e-9) { TMPQ2.setFromAxisAngle(TMPD.copy(w).divideScalar(wl), wl * dt); q.multiply(TMPQ2).normalize(); }
    // overstress
    if (Math.abs(gAero) > d.gLimit * 1.8 && settings.crashes === 'on') this.crash('The wings could not take the force. Pull up more gently.');
  }

  engine(dt, rho, V, M) {
    const d = this.def, sigma = rho / 1.225, thr = this.thr, run = this.engineOn && !this.fail.engine && this.fuel > 0;
    if (run && settings.fuel === 'on') this.fuel = Math.max(0, this.fuel - dt / (d.hours * 3600) * (0.18 + 0.82 * thr));
    if (d.engine === 'prop') {
      const target = run ? d.rpmIdle + thr * (d.rpmMax - d.rpmIdle) + V * 2 : Math.min(V * 14, 1400);
      this.rpm += (Math.min(target, d.rpmMax * 1.04) - this.rpm) * (1 - Math.exp(-dt / 0.6));
      const f = run ? clamp((this.rpm - d.rpmIdle * 0.85) / (d.rpmMax - d.rpmIdle * 0.85), 0, 1.05) : 0;
      this.thrust = Math.min(d.staticThrust * f * Math.sqrt(sigma), 0.8 * d.power * f * sigma / Math.max(V, 1));
    } else {
      const target = run ? 22 + thr * 78 : Math.min(V * 0.08, 12);
      const tau = this.n1 < 60 ? 2.4 : 1.2;
      this.n1 += (target - this.n1) * (1 - Math.exp(-dt / tau));
      const f = clamp((this.n1 - 22) / 78, 0, 1);
      let T = run && this.n1 > 18 ? d.thrust * Math.pow(sigma, 0.75) * (1 - 0.28 * Math.min(M, 1)) * (0.045 + 0.955 * Math.pow(f, 1.5)) : 0;
      if (this.reverse && this.onGround) T *= -0.45;
      this.thrust = T;
    }
  }

  ground(dt, F, Mo) {
    const d = this.def, q = this.quat, crashes = settings.crashes === 'on';
    let contact = false;
    const gearDown = this.gear > 0.98;
    const vG = Math.hypot(this.vel.x, this.vel.z);
    const f = this._f.copy(FWD).applyQuaternion(q); f.y = 0; f.normalize();
    const s = this._r.set(-f.z, 0, f.x); // right of the nose, level
    const rw = TMPR, vP = TMPV, Fw = TMPW, tw = TMPT;
    const press = (c, k, cd, mass, mu, muSide, steer, brake) => {
      rw.copy(c.r).applyQuaternion(q);
      const pen = c.gy - (this.pos.y + rw.y);
      if (pen <= 0) return false;
      vP.copy(this.omega).cross(c.r).applyQuaternion(q).add(this.vel);
      let N = k * pen - cd * vP.y; N = clamp(N, 0, mass * G * 12);
      let fx = f.x, fz = f.z, sx = s.x, sz = s.z;
      if (steer) { const cs = Math.cos(steer), sn = Math.sin(steer); fx = f.x * cs + s.x * sn; fz = f.z * cs + s.z * sn; sx = s.x * cs - f.x * sn; sz = s.z * cs - f.z * sn; }
      const vl = vP.x * fx + vP.z * fz, vs = vP.x * sx + vP.z * sz;
      const muL = mu + brake;
      const Fl = -clamp(vl * mass * 25, -muL * N, muL * N), Fs = -clamp(vs * mass * 25, -muSide * N, muSide * N);
      Fw.set(fx * Fl + sx * Fs, N, fz * Fl + sz * Fs);
      F.add(Fw);
      tw.crossVectors(rw, Fw).applyQuaternion(TMPQ.copy(q).invert());
      Mo.add(tw);
      c.pen = pen; c.vy = vP.y;
      return true;
    };
    if (gearDown) for (const w of this.wheels) {
      const grass = !w.onRunway, steer = w.nose ? this.ctl.r * d.steer * DEG * clamp(1 - vG / 30, 0.08, 1) : 0;
      const brk = w.main ? (this.park ? 0.9 : this.brake * d.brake * 1.2) : 0;
      const was = w.hit;
      w.hit = press(w, w.k, w.c, w.m, grass ? 0.06 : 0.018, grass ? 0.55 : 0.8, steer, brk);
      if (w.hit) {
        contact = true;
        if (!was && this.airTime > 1) this.touchdown(w);
        if (w.water && crashes) return this.crash('You landed in the water.');
        if (w.pen > d.compress * 3.2 && crashes) return this.crash('The landing gear broke: the touchdown was too hard.');
      }
    }
    for (const h of this.hard) {
      const hit = press(h, d.mass * G / 0.15, 2 * 0.6 * Math.sqrt(d.mass * G / 0.15 * d.mass), d.mass, 0.5, 0.5, 0, 0.3);
      if (!hit) continue;
      const speed = this.vel.length();
      if (crashes) {
        if (h.water) return this.crash('You flew into the water.');
        if (!gearDown && speed > 3) return this.crash('Belly landing: the landing gear was up. Press G to lower it before landing.');
        if (h.pen > 0.45 || h.vy < -3 || speed > 120) return this.crash('You hit the ground.');
        if (!h.scraped) this.events.push({ type: 'scrape' });
      }
      h.scraped = true;
      if (speed > 4) PlaneFX.sparks(this, h, speed);
      contact = true;
    }
    if (contact) { this.groundTime += dt; if (this.groundTime > 0.15) this.airTime = 0; }
    else { this.airTime += dt; this.groundTime = 0; }
    this.onGround = contact;
    // ground spoilers: up on touchdown at idle, down again when the throttle comes up
    if (d.hasSpoilers) { if (contact && this.thr < 0.05 && vG > 15 && this.armed) this.autoSpoiler = true; if (this.thr > 0.3 || vG < 3) this.autoSpoiler = false; }
  }

  touchdown(w) {
    const vs = this.vel.y;
    PlaneFX.touchdown(this, w, this.d.gs, vs);
    this.events.push({ type: 'touchdown', vs, bank: this.d.bank, pitch: this.d.pitch, speed: this.d.ias, lat: this.d.lat, lon: this.d.lon, runway: this.d.runway, t: this.t });
    if (vs < -this.def.vsLimit && settings.crashes === 'on') this.crash('The landing gear broke: the touchdown was too hard.');
  }
  crash(reason) {
    if (this.crashed) return;
    this.crashed = reason; this.events.push({ type: 'crash', reason });
  }

  readouts(dt) {
    const d = this.d, q = this.quat, f = TMPD.copy(FWD).applyQuaternion(q), u = TMPL.copy(Y_AXIS).applyQuaternion(q), r = TMPR.copy(X_AXIS).applyQuaternion(q);
    const atm = atmosphere(d.alt), wind = windAt(d.alt, d.agl, this.t, TMPW);
    const tas = TMPV.copy(this.vel).sub(wind).length();
    d.tas = tas; d.ias = tas * Math.sqrt(atm.rho / 1.225); d.gs = Math.hypot(this.vel.x, this.vel.z); d.mach = tas / atm.a;
    d.vs = this.vel.y; d.pitch = Math.asin(clamp(f.y, -1, 1)) * RAD;
    d.hdg = wrap360(Math.atan2(f.x, -f.z) * RAD); d.bank = Math.atan2(-r.y, u.y) * RAD;
    d.track = d.gs > 2 ? wrap360(Math.atan2(this.vel.x, -this.vel.z) * RAD) : d.hdg;
    if (this._lastHdg != null && dt > 0) d.turn = lerp(d.turn, wrap180(d.hdg - this._lastHdg) / dt, 1 - Math.exp(-dt * 3));
    this._lastHdg = d.hdg;
    d.aoa = this.alpha * RAD; d.g = this.specific ? this.specific.y / G : 1;
    d.slip = lerp(d.slip, clamp(-(this.specific ? this.specific.x : 0) / G * 4, -1, 1), 1 - Math.exp(-dt * 6));
    this.stallWarn = !this.onGround && d.ias > 8 && this.alpha > (this.aS ?? 0.25) - 2.5 * DEG;
  }

  // throttle and trim that hold a speed on a given climb (+) or descent (-) angle
  trimFor(Vms, gammaDeg, alt) {
    const d = this.def, atm = atmosphere(alt), qbar = 0.5 * atm.rho * Vms * Vms, flapF = this.flap / d.flapMax;
    const W = d.mass * G, CL = W * Math.cos(gammaDeg * DEG) / (qbar * d.S);
    const cl0 = d.CL0 + d.flapCL * flapF, alpha = (CL - cl0) / d.CLa;
    const CD = d.CD0 + this.kInd * CL * CL + d.flapCD * flapF + d.gearCD * this.gear;
    const T = Math.max(0, qbar * d.S * CD + W * Math.sin(gammaDeg * DEG));
    let thr;
    if (d.engine === 'prop') {
      const sigma = atm.rho / 1.225, per = Math.min(d.staticThrust * Math.sqrt(sigma), 0.8 * d.power * sigma / Vms), f = clamp(T / per, 0, 1.05);
      const rpm = d.rpmIdle * 0.85 + f * (d.rpmMax - d.rpmIdle * 0.85); // the engine's rpm also rises with airspeed (see engine())
      thr = clamp((rpm - d.rpmIdle - Vms * 2) / (d.rpmMax - d.rpmIdle), 0, 1);
    }
    else { const M = Vms / atm.a, full = d.thrust * Math.pow(atm.rho / 1.225, 0.75) * (1 - 0.28 * M); const fr = clamp((T / full - 0.045) / 0.955, 0, 1); thr = clamp(Math.pow(fr, 1 / 1.5), 0, 1); }
    const trim = clamp(-(d.Cm0 + d.Cma * alpha + d.flapCm * flapF) / d.Cmtrim, -1, 1);
    return { alpha, thr, trim };
  }
  // pilot stick (-1..1) → what the surfaces get
  stick(e, a) {
    const q = Math.max(this.qbar || 0, 1), V = Math.max(this.d.tas, 20);
    return { e: e * Math.min(1, this.kStickE / q), a: a * Math.min(1, this.kStickA / V) };
  }
  // put the engine straight at the throttle setting (no spool-up wait)
  settleEngine() {
    const d = this.def;
    if (d.engine === 'prop') this.rpm = d.rpmIdle + this.thr * (d.rpmMax - d.rpmIdle) + this.vel.length() * 2; else this.n1 = 22 + this.thr * 78;
  }
  // place helpers
  setHeading(hdg, pitchDeg = 0, bankDeg = 0) {
    this.quat.setFromEuler(new THREE.Euler(pitchDeg * DEG, -hdg * DEG, -bankDeg * DEG, 'YXZ'));
  }

  // keep the 3D model in step
  sync(dt, camDist) {
    const p = this.parts, M = this.def.model;
    this.root.position.copy(this.pos); this.root.quaternion.copy(this.quat);
    for (const e of p.elev || []) e.userData.set(-this.ctl.e * 0.42);
    for (const e of p.ailR || []) e.userData.set(-this.ctl.a * 0.35);
    for (const e of p.ailL || []) e.userData.set(this.ctl.a * 0.35);
    for (const e of p.rudder || []) e.userData.set(this.ctl.r * 0.45);
    for (const e of p.flap || []) e.userData.set(this.flap * DEG);
    for (const e of p.spoiler || []) e.userData.set(-this.spoiler * 0.85);
    p.gear.forEach((leg, i) => {
      const k = 1 - this.gear;
      if (i === 0) leg.rotation.x = k * 1.65; else leg.rotation.z = (i === 1 ? 1 : -1) * k * 1.55;
      leg.visible = this.gear > 0.03;
    });
    PlaneModel.spin(p, this.def.engine === 'prop' ? this.rpm : 0, dt);
    for (const f of p.fans || []) f.rotation.z += this.n1 / 100 * 60 * dt;
    if (this.onGround) { const v = this.d.gs; for (const w of p.wheels) w.rotation.x -= v * dt / w.userData.r; }
    PlaneModel.lights(this.root, p, this.lights, this.t, this.onGround, this.engineOn, this.d.agl < 1500 || this.onGround);
    this.root.visible = true;
    PlaneEnv.update(performance.now() / 1000);
    const fdt = this.t - (this._fxT ?? this.t); this._fxT = this.t;
    PlaneFX.plane(this, fdt);
    PlaneModel.shadow(this.root, p, this.d.groundH, !!this.d.runway, this.def.len);
  }
}
const TMPQ = new THREE.Quaternion(), TMPQ2 = new THREE.Quaternion(), TMPF = V3(), TMPM = V3(), TMPD = V3(), TMPL = V3(), TMPR = V3(), TMPV = V3(), TMPW = V3(), TMPT = V3();
