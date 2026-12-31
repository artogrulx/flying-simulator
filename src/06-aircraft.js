// ===== Aircraft: data and 3D models (all original designs) =====
// Axes on the plane: x right, y up, z back (the nose points to -z). Units: metres, kg, seconds; speeds in knots where named v*.
const PLANES = [
  {
    id: 'trainer', name: 'Sparrow T1', kind: 'Trainer · one propeller', desc: 'Easy and forgiving. Best for learning, sightseeing and landings.',
    engine: 'prop', power: 100e3, staticThrust: 2600, rpmIdle: 750, rpmMax: 2700, mass: 1050, S: 16.2, b: 11, c: 1.5, I: [1825, 2667, 1285],
    CL0: 0.25, CLa: 5.0, CLmax: 1.5, CD0: 0.034, e: 0.75, mcrit: 0.6,
    flaps: [0, 10, 20, 30], flapNames: ['UP', '10°', '20°', '30°'], flapRate: 6, flapCL: 0.6, flapCD: 0.055, flapCm: 0.02,
    gearRetract: false, gearCD: 0.012, spoilerCD: 0, hasSpoilers: false, hasReverse: false,
    Cm0: 0.04, Cma: -0.95, Cmde: 0.5, Cmq: -15, Cmtrim: 0.22,
    Clb: -0.12, Clda: 0.095, Clp: -0.5, Clr: 0.06, Cnb: 0.075, Cndr: 0.028, Cnr: -0.12, Cnda: -0.006, Cnp: -0.03, CYb: -0.6,
    vr: 55, vapp: 65, vy: 74, vcruise: 110, vne: 163, vs0: 42, vs1: 50, vfe: 85, vno: 129, ceiling: 4300, gLimit: 4.4, vsLimit: 4.8,
    nose: [0, -1.33, -1.55], main: [1.25, -1.33, 0.5], wheelR: 0.27, compress: 0.1, steer: 30, brake: 0.55,
    rollRate: 45, eye: [-0.28, 0.62, -0.55], len: 8.3, approachFlaps: 3, takeoffFlaps: 1, cruiseAlt: 1500,
    model: { len: 8.3, rad: 0.62, wingY: 0.95, wingZ: -0.35, span: 11, cr: 1.6, ct: 1.15, sweep: 0.05, dihedral: 1.7, thick: 0.16, high: true,
      tailZ: 3.3, hspan: 3.4, hcr: 1.1, hct: 0.75, fin: 1.6, fcr: 1.4, fct: 0.85, engine: 'nose', canopy: 'cabin', strut: true,
      colors: ['#f4f5f7', '#c62828', '#1d3557'], livery: 'stripe', reg: 'FS-TRN', prop: { r: 0.95, n: 2, pitch: 1.6 }, tc: [0.15, 0.12], camber: 0.02, washout: 2, pants: true },
  },
  {
    id: 'aero', name: 'Kestrel X', kind: 'Aerobatic · one propeller', desc: 'Light, powerful and very quick to roll. Made for rings and races.',
    engine: 'prop', power: 245e3, staticThrust: 5600, rpmIdle: 800, rpmMax: 2700, mass: 820, S: 11.6, b: 7.5, c: 1.6, I: [1300, 1900, 700],
    CL0: 0.05, CLa: 5.0, CLmax: 1.38, CD0: 0.026, e: 0.8, mcrit: 0.6,
    flaps: [0, 15], flapNames: ['UP', 'DOWN'], flapRate: 10, flapCL: 0.35, flapCD: 0.03, flapCm: 0,
    gearRetract: false, gearCD: 0.01, spoilerCD: 0, hasSpoilers: false, hasReverse: false,
    Cm0: 0.0, Cma: -0.55, Cmde: 0.6, Cmq: -10, Cmtrim: 0.2,
    Clb: -0.02, Clda: 0.2, Clp: -0.42, Clr: 0.05, Cnb: 0.085, Cndr: 0.04, Cnr: -0.11, Cnda: -0.002, Cnp: -0.02, CYb: -0.7,
    vr: 60, vapp: 75, vy: 95, vcruise: 160, vne: 220, vs0: 50, vs1: 55, vfe: 110, vno: 180, ceiling: 4800, gLimit: 10, vsLimit: 4.8,
    nose: [0, -1.18, -1.4], main: [1.05, -1.18, 0.38], wheelR: 0.25, compress: 0.09, steer: 30, brake: 0.55,
    rollRate: 360, eye: [0, 0.74, 0.2], len: 6.9, approachFlaps: 1, takeoffFlaps: 0, cruiseAlt: 1200,
    model: { len: 6.9, rad: 0.55, wingY: -0.3, wingZ: -0.5, span: 7.5, cr: 1.95, ct: 1.15, sweep: 0.15, dihedral: 0, thick: 0.2, high: false,
      tailZ: 2.85, hspan: 3.0, hcr: 1.0, hct: 0.7, fin: 1.3, fcr: 1.3, fct: 0.8, engine: 'nose', canopy: 'bubble',
      colors: ['#ffd23f', '#e63946', '#14213d'], livery: 'sunburst', reg: 'FS-KXA', prop: { r: 0.95, n: 3, pitch: 1.9 }, tc: [0.16, 0.12], camber: 0, washout: 0, pants: true },
  },
  {
    id: 'bizjet', name: 'Swift Jet', kind: 'Business jet · two engines', desc: 'Fast and high. Gear, spoilers, reverse thrust and a full autopilot.',
    engine: 'jet', thrust: 32e3, mass: 8200, S: 30, b: 15.6, c: 2.1, I: [60000, 92000, 34000],
    CL0: 0.15, CLa: 5.2, CLmax: 1.3, CD0: 0.022, e: 0.8, mcrit: 0.84,
    flaps: [0, 15, 30, 40], flapNames: ['UP', '15', '30', '40'], flapRate: 4, flapCL: 0.85, flapCD: 0.06, flapCm: -0.02,
    gearRetract: true, gearCD: 0.018, spoilerCD: 0.05, hasSpoilers: true, hasReverse: true,
    Cm0: 0.03, Cma: -1.1, Cmde: 0.62, Cmq: -18, Cmtrim: 0.2,
    Clb: -0.07, Clda: 0.1, Clp: -0.45, Clr: 0.08, Cnb: 0.09, Cndr: 0.035, Cnr: -0.14, Cnda: -0.004, Cnp: -0.03, CYb: -0.7,
    vr: 110, vapp: 120, vy: 180, vcruise: 420, vne: 340, vs0: 92, vs1: 105, vfe: 200, vno: 300, ceiling: 13700, gLimit: 3.5, vsLimit: 4.0, mmo: 0.88,
    nose: [0, -1.45, -5.6], main: [1.6, -1.45, 0.6], wheelR: 0.33, compress: 0.12, steer: 35, brake: 0.5,
    rollRate: 42, eye: [-0.45, 0.55, -5.0], len: 15.5, approachFlaps: 3, takeoffFlaps: 1, cruiseAlt: 9000,
    model: { len: 15.5, rad: 0.95, wingY: -0.55, wingZ: 0.6, span: 15.6, cr: 3.0, ct: 1.2, sweep: 1.6, dihedral: 3, thick: 0.3, high: false,
      tailZ: 6.6, hspan: 5.6, hcr: 1.6, hct: 0.9, fin: 2.6, fcr: 2.6, fct: 1.6, ttail: true, engine: 'rear', canopy: 'jet',
      colors: ['#f6f7f9', '#1b4f9c', '#0d2240'], livery: 'cheat', reg: 'FS-SWJ', tc: [0.13, 0.1], camber: 0.015, washout: 2, winglet: 0.9, wingColor: '#e9ecf0' },
  },
  {
    id: 'liner', name: 'Albatross Liner', kind: 'Airliner · two engines', desc: 'A big passenger jet. Heavy and slow to turn: fly it smoothly.',
    engine: 'jet', thrust: 240e3, mass: 64000, S: 122.6, b: 34, c: 4.2, I: [3.0e6, 4.2e6, 1.4e6],
    CL0: 0.2, CLa: 5.5, CLmax: 1.4, CD0: 0.021, e: 0.8, mcrit: 0.79,
    flaps: [0, 5, 10, 15, 25, 35], flapNames: ['UP', '1', '2', '3', '4', 'FULL'], flapRate: 2.5, flapCL: 1.15, flapCD: 0.07, flapCm: -0.03,
    gearRetract: true, gearCD: 0.016, spoilerCD: 0.06, hasSpoilers: true, hasReverse: true,
    Cm0: 0.03, Cma: -1.2, Cmde: 0.68, Cmq: -20, Cmtrim: 0.22,
    Clb: -0.08, Clda: 0.085, Clp: -0.45, Clr: 0.08, Cnb: 0.1, Cndr: 0.04, Cnr: -0.15, Cnda: -0.004, Cnp: -0.03, CYb: -0.75,
    vr: 140, vapp: 138, vy: 250, vcruise: 450, vne: 350, vs0: 110, vs1: 140, vfe: 215, vno: 320, ceiling: 12000, gLimit: 2.5, vsLimit: 3.6, mmo: 0.82,
    nose: [0, -3.7, -12.6], main: [3.8, -3.7, 1.0], wheelR: 0.6, compress: 0.15, steer: 40, brake: 0.45,
    rollRate: 20, eye: [-0.55, 1.15, -15.9], len: 37.6, approachFlaps: 5, takeoffFlaps: 2, cruiseAlt: 10500,
    model: { len: 37.6, rad: 2.0, wingY: -1.1, wingZ: 0.2, span: 34, cr: 6.2, ct: 1.6, sweep: 7.5, dihedral: 5, thick: 0.6, high: false,
      tailZ: 15.5, hspan: 12.4, hcr: 3.6, hct: 1.6, fin: 6.0, fcr: 5.6, fct: 2.4, engine: 'wing', canopy: 'liner',
      colors: ['#f7f8fa', '#2a62c9', '#0f2a5c'], livery: 'tail', reg: 'FS-ALB', title: 'ALBATROSS', tc: [0.14, 0.1], camber: 0.02, washout: 3, winglet: 2.3, kink: [0.34, 0.6], wingColor: '#cfd4db', belly: true },
  },
];
for (const p of PLANES) { p.flapMax = p.flaps[p.flaps.length - 1] || 1; p.hours = { trainer: 4, aero: 2, bizjet: 3.5, liner: 5 }[p.id]; } // hours: how long full tanks last at full power

// Paint schemes to choose from, per plane: [base, accent, dark] colours and a pattern. The first is the plane's own.
// Patterns: stripe, sunburst, cheat, tail, wave, checker, twotone, solid. All names and designs are made up.
const PLANE_LIVERIES = {
  trainer: [
    { name: 'Classic', style: 'stripe', colors: ['#f4f5f7', '#c62828', '#1d3557'] },
    { name: 'Sunrise', style: 'wave', colors: ['#fff3df', '#ff8a1f', '#8a1c5c'] },
    { name: 'Flight school', style: 'checker', colors: ['#ffd23f', '#e8a400', '#15181d'] },
    { name: 'Coastal', style: 'twotone', colors: ['#f1f8fb', '#2a86b5', '#0a3550'] },
    { name: 'Night owl', style: 'stripe', colors: ['#232a33', '#18e0ff', '#9af2ff'] },
  ],
  aero: [
    { name: 'Sunburst', style: 'sunburst', colors: ['#ffd23f', '#e63946', '#14213d'] },
    { name: 'Redline', style: 'cheat', colors: ['#e8e9ec', '#d9202f', '#101319'] },
    { name: 'Race checks', style: 'checker', colors: ['#f4f4f5', '#e63946', '#111317'] },
    { name: 'Stealth', style: 'solid', colors: ['#1d2127', '#ff5a1f', '#ffb089'] },
    { name: 'Glacier', style: 'wave', colors: ['#e9f6ff', '#2f9bff', '#0a2a63'] },
  ],
  bizjet: [
    { name: 'Swift blue', style: 'cheat', colors: ['#f6f7f9', '#1b4f9c', '#0d2240'], wingColor: '#e9ecf0' },
    { name: 'Executive', style: 'twotone', colors: ['#f4efe4', '#9b7a3c', '#3b2c14'], wingColor: '#ece6d8' },
    { name: 'Black and gold', style: 'cheat', colors: ['#1a1d23', '#d8b24a', '#f5dd8c'], wingColor: '#262a31' },
    { name: 'Crimson', style: 'wave', colors: ['#f6f7f9', '#cf2231', '#3d0a10'], wingColor: '#e9ecf0' },
    { name: 'Emerald', style: 'solid', colors: ['#eef3f1', '#0f8a63', '#0a3d2d'], wingColor: '#dfe7e3' },
  ],
  liner: [
    { name: 'Albatross', style: 'tail', colors: ['#f7f8fa', '#2a62c9', '#0f2a5c'], title: 'ALBATROSS', wingColor: '#cfd4db' },
    { name: 'Solara', style: 'tail', colors: ['#fbf4ea', '#f06a1d', '#6b2a0c'], title: 'SOLARA', wingColor: '#d9d2c8' },
    { name: 'Meridian', style: 'tail', colors: ['#f1f5f8', '#0e7c6b', '#073f37'], title: 'MERIDIAN', wingColor: '#cfd6da' },
    { name: 'Graphite', style: 'twotone', colors: ['#f3f4f6', '#4a5360', '#1b1f26'], title: 'ALBATROSS', wingColor: '#bfc5cc' },
  ],
};
const liveryOf = (id, i) => { const l = PLANE_LIVERIES[id] || []; return l[i] || l[0]; };

const PlaneModel = (() => {
  const TAU = Math.PI * 2, hq = () => settings.quality !== 'low';
  const canvas = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return c; };
  const tex = (c, srgb = true) => { const t = new THREE.CanvasTexture(c); if (srgb) t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4; return t; };

  // ---- shapes ----
  // A surface through rings of points, each ring going round once. A point given twice makes a sharp edge there.
  // seam: the first and last point of each ring are the same place (for the texture) and their normals are shared.
  // Faces are turned outwards (the closed shape must have positive volume).
  function loft(rings, { caps = true, seam = false, uvs = null } = {}) {
    const K = rings[0].length, n = rings.length, pos = [], uv = [], idx = [];
    rings.forEach((r, i) => r.forEach((p, k) => { pos.push(p[0], p[1], p[2]); const t = uvs ? uvs(i, k) : [k / (K - 1), i / (n - 1)]; uv.push(t[0], t[1]); }));
    const span = seam ? K - 1 : K;
    for (let i = 0; i < n - 1; i++) for (let k = 0; k < span; k++) { const a = i * K + k, b = i * K + (k + 1) % K; idx.push(a, a + K, b, b, a + K, b + K); }
    if (caps) for (const i of [0, n - 1]) {
      const r = rings[i], base = pos.length / 3, c = [0, 1, 2].map(j => r.reduce((t, p) => t + p[j], 0) / K), v = uv[i * K * 2 + 1];
      pos.push(...c); uv.push(0.5, v); for (const p of r) { pos.push(p[0], p[1], p[2]); uv.push(0.5, v); }
      for (let k = 0; k < K; k++) idx.push(...(i === 0 ? [base, base + 1 + k, base + 1 + (k + 1) % K] : [base, base + 1 + (k + 1) % K, base + 1 + k]));
    }
    let vol = 0;
    for (let t = 0; t < idx.length; t += 3) {
      const a = idx[t] * 3, b = idx[t + 1] * 3, c = idx[t + 2] * 3;
      vol += pos[a] * (pos[b + 1] * pos[c + 2] - pos[b + 2] * pos[c + 1]) - pos[a + 1] * (pos[b] * pos[c + 2] - pos[b + 2] * pos[c]) + pos[a + 2] * (pos[b] * pos[c + 1] - pos[b + 1] * pos[c]);
    }
    if (vol < 0) for (let t = 0; t < idx.length; t += 3) { const s = idx[t + 1]; idx[t + 1] = idx[t + 2]; idx[t + 2] = s; }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); geo.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2)); geo.setIndex(idx);
    geo.computeVertexNormals();
    if (seam) {
      const N = geo.attributes.normal, v = new THREE.Vector3();
      for (let i = 0; i < n; i++) { const a = i * K, b = a + K - 1; v.set(N.getX(a) + N.getX(b), N.getY(a) + N.getY(b), N.getZ(a) + N.getZ(b)).normalize(); N.setXYZ(a, v.x, v.y, v.z); N.setXYZ(b, v.x, v.y, v.z); }
    }
    return geo;
  }
  // round shapes along an axis (z, or x for wheels): profile of [radius, position]
  function lathe(profile, c = [0, 0, 0], K = 24, axis = 'z', caps = true) {
    return loft(profile.map(([r, a]) => { const ring = []; for (let k = 0; k < K; k++) { const t = k / K * TAU, u = r * Math.cos(t), w = r * Math.sin(t); ring.push(axis === 'z' ? [c[0] + u, c[1] + w, c[2] + a] : [c[0] + a, c[1] + u, c[2] + w]); } return ring; }), { caps });
  }
  // a smooth curve through keys (no overshoot)
  function pchip(xs, ys) {
    const n = xs.length, h = [], d = [], m = [];
    for (let i = 0; i < n - 1; i++) { h[i] = xs[i + 1] - xs[i]; d[i] = (ys[i + 1] - ys[i]) / h[i]; }
    m[0] = d[0]; m[n - 1] = d[n - 2];
    for (let i = 1; i < n - 1; i++) { const w1 = 2 * h[i] + h[i - 1], w2 = h[i] + 2 * h[i - 1]; m[i] = d[i - 1] * d[i] <= 0 ? 0 : (w1 + w2) / (w1 / d[i - 1] + w2 / d[i]); }
    return x => {
      let i = 0; while (i < n - 2 && x > xs[i + 1]) i++;
      const t = clamp((x - xs[i]) / h[i], 0, 1), t2 = t * t, t3 = t2 * t;
      return (2 * t3 - 3 * t2 + 1) * ys[i] + (t3 - 2 * t2 + t) * h[i] * m[i] + (-2 * t3 + 3 * t2) * ys[i + 1] + (t3 - t2) * h[i] * m[i + 1];
    };
  }
  // fuselage cross-sections along the length t (0 nose → 1 tail): half width, top, bottom and centre height (× radius)
  const BODY = {
    cabin: { ex: 2.6, k: [[0, .30, .28, .30, -.12], [.02, .52, .45, .58, -.12], [.08, .68, .58, .82, -.10], [.18, .78, .64, .95, -.06], [.235, .80, .68, .98, -.04], [.33, .84, 1.42, 1, 0], [.45, .84, 1.48, .98, 0], [.56, .80, 1.40, .90, .02], [.66, .66, 1.05, .70, .08], [.80, .42, .70, .38, .22], [.92, .24, .50, .15, .32], [1, .10, .36, .04, .38]] },
    bubble: { ex: 2.3, k: [[0, .28, .28, .28, -.05], [.03, .55, .55, .6, -.05], [.1, .75, .72, .85, -.03], [.25, .85, .8, .95, 0], [.4, .85, .82, .95, 0], [.55, .8, .8, .9, .02], [.7, .58, .65, .62, .1], [.85, .36, .5, .3, .2], [1, .1, .32, .05, .28]] },
    jet: { ex: 2.05, k: [[0, .06, .06, .06, -.25], [.02, .35, .32, .36, -.22], [.05, .58, .55, .58, -.18], [.09, .76, .74, .78, -.12], [.14, .9, .92, .92, -.04], [.22, .98, 1, .98, 0], [.55, 1, 1, 1, 0], [.72, .9, .95, .82, .08], [.85, .66, .78, .5, .22], [.95, .38, .55, .22, .35], [1, .18, .4, .06, .4]] },
    liner: { ex: 2.0, k: [[0, .05, .05, .05, -.3], [.015, .32, .3, .34, -.28], [.035, .55, .52, .58, -.22], [.06, .74, .74, .78, -.14], [.09, .88, .92, .92, -.06], [.14, .97, 1, .98, 0], [.2, 1, 1, 1, 0], [.78, 1, 1, 1, 0], [.86, .88, .95, .72, .12], [.93, .6, .78, .36, .3], [.98, .3, .55, .1, .42], [1, .14, .45, .04, .46]] },
  };
  function bodyShape(m) {
    const B = BODY[m.canopy], f = [1, 2, 3, 4].map(j => pchip(B.k.map(k => k[0]), B.k.map(k => k[j])));
    return t => ({ hw: f[0](t) * m.rad, top: f[1](t) * m.rad, bot: f[2](t) * m.rad, cy: f[3](t) * m.rad, ex: B.ex });
  }
  function bodyGeo(m, shape) {
    const N = 64, K = hq() ? 48 : 32, rings = [];
    for (let i = 0; i < N; i++) {
      const t = 0.5 - 0.5 * Math.cos(Math.PI * i / (N - 1)), s = shape(t), z = (t - 0.5) * m.len, ring = [];
      for (let k = 0; k <= K; k++) {
        const a = k / K * TAU, sn = Math.sin(a), cs = Math.cos(a), e = 2 / s.ex;
        ring.push([s.hw * Math.sign(sn) * Math.abs(sn) ** e, s.cy + (cs >= 0 ? s.top : s.bot) * Math.sign(cs) * Math.abs(cs) ** e, z]);
      }
      rings.push(ring);
    }
    return loft(rings, { seam: true, uvs: (i, k) => [k / K, 0.5 + 0.5 * Math.cos(Math.PI * i / (N - 1))] });
  }

  // ---- wings ----
  // NACA 4-digit section: upper and lower height at chord fraction x
  function foilY(x, tc, m, p) {
    const yt = 5 * tc * (0.2969 * Math.sqrt(x) - 0.126 * x - 0.3516 * x * x + 0.2843 * x ** 3 - 0.1036 * x ** 4);
    const yc = m <= 0 ? 0 : x < p ? m / (p * p) * (2 * p * x - x * x) : m / ((1 - p) ** 2) * (1 - 2 * p + 2 * p * x - x * x);
    return [yc + yt, yc - yt];
  }
  // the chord positions round a section between f0 and f1: [x, +1 upper / -1 lower], corners given twice
  function foilRing(f0, f1, n) {
    const xs = [];
    for (let i = 0; i <= n; i++) { const s = i / n; xs.push(f0 < 0.001 ? f1 * (1 - Math.cos(Math.PI * s / 2)) : f0 + (f1 - f0) * (0.5 - 0.5 * Math.cos(Math.PI * s))); }
    const r = [];
    if (f1 < 0.999) r.push([f1, 1]);
    for (let i = n; i >= 0; i--) r.push([xs[i], 1]);
    if (f0 > 0.001) r.push([f0, 1], [f0, -1]);
    for (let i = f0 > 0.001 ? 0 : 1; i <= n; i++) r.push([xs[i], -1]);
    if (f1 < 0.999) r.push([f1, -1]);
    return r;
  }
  // point of a station's section: le, chord c, thickness direction n, twist tw (nose down), thickness tc, camber m
  function foilPoint(s, x, side) {
    const [yu, yl] = foilY(x, s.tc, s.m || 0, 0.4), y = side > 0 ? yu : yl, dx = x - 0.25;
    const X = 0.25 + dx * Math.cos(s.tw || 0) - y * Math.sin(s.tw || 0), Y = dx * Math.sin(s.tw || 0) + y * Math.cos(s.tw || 0);
    return [s.le[0] + s.n[0] * Y * s.c, s.le[1] + s.n[1] * Y * s.c, s.le[2] + X * s.c + s.n[2] * Y * s.c];
  }
  function surface(st, f0, f1) {
    const ring = foilRing(f0, f1, hq() ? 12 : 8);
    return loft(st.map(s => ring.map(([x, side]) => foilPoint(s, x, side))), { uvs: (i, k) => [ring[k][1] > 0 ? (1 - ring[k][0]) / 2 : (1 + ring[k][0]) / 2, st[i].v ?? i / (st.length - 1)] });
  }
  function roundTip(st) { // two shrinking sections past the tip
    const a = st[st.length - 2], b = st[st.length - 1], d = [0, 1, 2].map(i => b.le[i] - a.le[i]), L = Math.hypot(...d), u = d.map(v => v / L);
    const T = b.c * b.tc;
    return [...st, ...[[0.35, 0.65, 0.97], [0.55, 0.22, 0.9]].map(([o, k, c]) => ({ ...b, le: [b.le[0] + u[0] * T * o, b.le[1] + u[1] * T * o, b.le[2] + u[2] * T * o + b.c * (1 - c) * 0.3], c: b.c * c, tc: b.tc * k }))];
  }
  // a surface hinged on a line, turning about that line
  function hinged(geo, a, b, mat, side = 1) {
    const axis = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]).normalize();
    const pivot = new THREE.Group(); pivot.position.set(...a);
    const q = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(1, 0, 0), axis);
    pivot.quaternion.copy(q);
    geo.applyMatrix4(new THREE.Matrix4().compose(pivot.position, q, new THREE.Vector3(1, 1, 1)).invert());
    const mesh = new THREE.Mesh(geo, mat); const hold = new THREE.Group(); hold.add(mesh); pivot.add(hold);
    pivot.userData.set = ang => { hold.rotation.x = ang * side; };
    pivot.userData.mesh = mesh;
    return pivot;
  }
  const hingePt = (s, x) => { const [yu, yl] = foilY(x, s.tc, s.m || 0, 0.4); return [s.le[0] + s.n[0] * (yu + yl) / 2 * s.c, s.le[1] + s.n[1] * (yu + yl) / 2 * s.c, s.le[2] + x * s.c]; };
  // a wing or tailplane half (s = 1 right, -1 left) or the fin: stations from a planform function
  function lifting(o, at, mats, parts, shadow) {
    const g = new THREE.Group(), stationsIn = (a, b) => { const fs = [a, ...(o.breaks || []).filter(f => f > a && f < b), b]; return fs.map(at); };
    let main = stationsIn(0, 1); if (!o.noTip) main = roundTip(main);
    const body = new THREE.Mesh(surface(main, 0, o.hinge), mats.skin); g.add(body); shadow.push(body);
    for (const [a, b, name, side] of o.moving) {
      const st = stationsIn(a, b), A = st[0], B = st[st.length - 1];
      const p = hinged(surface(st, o.hinge, 1), hingePt(A, o.hinge), hingePt(B, o.hinge), mats.cs, side);
      g.add(p); (parts[name] ??= []).push(p); shadow.push(p.userData.mesh);
    }
    for (const [a, b] of o.fixed || []) g.add(new THREE.Mesh(surface(stationsIn(a, b), o.hinge, 1), mats.cs));
    return g;
  }

  // ---- paint ----
  // Texture of the fuselage: across = once round (0 top, 0.25 right side, 0.5 belly, 0.75 left), down = nose → tail.
  function liveries(m) {
    const W = hq() ? 1024 : 512, H = W * 2, L = m.len, R = m.rad;
    const ctx = () => { const c = canvas(W, H); return [c, c.getContext('2d')]; };
    const [cP, g] = ctx(), [cG, gl] = ctx();
    const U = th => th / 360 * W, T = t => t * H, mu = W / (TAU * R), mt = H / L;
    const [base, accent, dark] = m.colors;
    const side = (gg, fn) => { fn(gg, th => U(th)); gg.save(); gg.translate(W, 0); gg.scale(-1, 1); fn(gg, th => U(th)); gg.restore(); };
    const poly = (gg, pts, u) => { gg.beginPath(); pts.forEach(([th, t], i) => i ? gg.lineTo(u(th), T(t)) : gg.moveTo(u(th), T(t))); gg.closePath(); gg.fill(); };
    const band = (gg, u, th0, th1, t0, t1, up = 0) => { // a stripe along the length, rising by `up` degrees towards the tail
      const N = 24, a = [], b = []; for (let i = 0; i <= N; i++) { const t = lerp(t0, t1, i / N), r = smooth(0.6, 1, t) * up; a.push([th0 - r, t]); b.unshift([th1 - r, t]); }
      poly(gg, [...a, ...b], u);
    };
    g.fillStyle = base; g.fillRect(0, 0, W, H);
    // glass (also used for the inside view and the shine): drawn into gl in white
    gl.fillStyle = '#000'; gl.fillRect(0, 0, W, H); gl.fillStyle = '#fff';
    const roundRect = (gg, u, th, t, wM, hM) => { const w = wM * mt, h = hM * mu; gg.beginPath(); gg.roundRect(u(th) - h / 2, T(t) - w / 2, h, w, Math.min(w, h) * 0.45); gg.fill(); };
    if (m.belly) { g.fillStyle = '#c3c8cf'; g.fillRect(U(125), 0, U(110), H); }
    if (m.livery === 'stripe') side(g, (gg, u) => { gg.fillStyle = accent; band(gg, u, 97, 105, 0.03, 1, 26); gg.fillStyle = dark; band(gg, u, 106, 109, 0.03, 1, 26); });
    if (m.livery === 'sunburst') side(g, (gg, u) => {
      gg.fillStyle = accent; const c = [96, 0.3], n = 14; // rays from a point on the side
      for (let i = 0; i < n; i += 2) { const a = i / n * TAU, b = (i + 1) / n * TAU, r = (q, k) => [c[0] + Math.cos(q) * 70 * k, c[1] + Math.sin(q) * 0.5 * k]; poly(gg, [r(a, 0.12), r(a, 1), r(b, 1), r(b, 0.12)], u); }
      gg.beginPath(); gg.ellipse(u(c[0]), T(c[1]), Math.abs(u(c[0] + 7) - u(c[0])), T(0.045), 0, 0, TAU); gg.fill();
      gg.fillStyle = dark; band(gg, u, 150, 156, 0.02, 1, 0);
    });
    if (m.livery === 'wave') side(g, (gg, u) => { gg.fillStyle = accent; band(gg, u, 99, 108, 0.02, 1, 42); gg.fillStyle = dark; band(gg, u, 110, 113, 0.02, 1, 58); gg.fillStyle = accent; band(gg, u, 94, 96.5, 0.02, 1, 26); });
    if (m.livery === 'twotone') side(g, (gg, u) => { gg.fillStyle = accent; band(gg, u, 103, 182, 0.035, 1, 0); gg.fillStyle = dark; band(gg, u, 100.5, 103, 0.035, 1, 0); });
    if (m.livery === 'solid') side(g, (gg, u) => { gg.fillStyle = accent; band(gg, u, 96, 99.5, 0.03, 1, 0); gg.fillStyle = dark; band(gg, u, 100.5, 101.5, 0.03, 1, 0); });
    if (m.livery === 'checker') side(g, (gg, u) => {
      const dth = 11, cell = dth / 360 * TAU * R / L; gg.fillStyle = accent; band(gg, u, 80, 82, 0.05, 1, 0); band(gg, u, 104, 106, 0.05, 1, 0);
      gg.fillStyle = dark; for (let r = 0; r < 2; r++) for (let k = 0, t = 0.08; t < 0.97; k++, t += cell) if ((k + r) % 2) poly(gg, [[82 + r * dth, t], [82 + (r + 1) * dth, t], [82 + (r + 1) * dth, t + cell], [82 + r * dth, t + cell]], u);
    });
    if (m.livery === 'cheat') side(g, (gg, u) => { gg.fillStyle = accent; band(gg, u, 92, 99, 0.02, 1, 30); gg.fillStyle = dark; band(gg, u, 100, 102.5, 0.02, 1, 30); });
    if (m.livery === 'tail') side(g, (gg, u) => { gg.fillStyle = accent; band(gg, u, 90, 96, 0.04, 0.97, 35); gg.fillStyle = dark; band(gg, u, 97, 99, 0.04, 0.97, 35); });
    // windows
    const glass = fn => { side(gl, fn); side(g, fn); };
    g.fillStyle = '#121a24';
    if (m.canopy === 'cabin') glass((gg, u) => {
      poly(gg, [[0, 0.243], [50, 0.24], [62, 0.33], [0, 0.335]], u);       // windscreen
      poly(gg, [[62, 0.345], [62, 0.47], [88, 0.465], [86, 0.35]], u);     // door
      poly(gg, [[64, 0.48], [64, 0.6], [80, 0.585], [86, 0.48]], u);       // rear side window
      poly(gg, [[0, 0.575], [34, 0.575], [26, 0.64], [0, 0.645]], u);       // rear window
    });
    if (m.canopy === 'bubble') side(g, (gg, u) => { gg.fillStyle = '#1d232b'; poly(gg, [[0, 0.40], [55, 0.41], [62, 0.5], [55, 0.62], [0, 0.64]], u); });
    if (m.canopy === 'jet') glass((gg, u) => {
      poly(gg, [[6, 0.088], [30, 0.084], [32, 0.118], [6, 0.123]], u); poly(gg, [[33, 0.084], [52, 0.09], [55, 0.13], [35, 0.118]], u);
      poly(gg, [[57, 0.105], [74, 0.11], [74, 0.14], [58, 0.143]], u);
      for (let i = 0; i < 7; i++) roundRect(gg, u, 74, 0.24 + i * 0.054, 0.33, 0.42);
    });
    if (m.canopy === 'liner') glass((gg, u) => {
      poly(gg, [[5, 0.036], [38, 0.033], [40, 0.056], [5, 0.06]], u); poly(gg, [[41, 0.035], [58, 0.044], [60, 0.068], [42, 0.057]], u);
      poly(gg, [[61, 0.052], [70, 0.058], [70, 0.075], [62, 0.073]], u);
      for (let t = 0.19; t < 0.86; t += 0.53 / L) if (Math.abs(t - 0.43) > 0.012 && Math.abs(t - 0.47) > 0.012) roundRect(gg, u, 77, t, 0.23, 0.33);
    });
    // doors and panel lines
    g.strokeStyle = 'rgba(40,50,60,.35)'; g.lineWidth = Math.max(1, W / 700);
    const door = (t, wM, hM, th = 92) => side(g, (gg, u) => { gg.beginPath(); gg.roundRect(u(th) - hM * mu / 2, T(t) - wM * mt / 2, hM * mu, wM * mt, wM * mt * 0.2); gg.stroke(); });
    if (m.canopy === 'liner') { door(0.115, 0.82, 1.85, 88); door(0.88, 0.82, 1.85, 88); door(0.43, 0.5, 0.95, 80); door(0.47, 0.5, 0.95, 80); }
    if (m.canopy === 'jet') door(0.2, 0.75, 1.35, 88);
    g.strokeStyle = 'rgba(40,50,60,.12)';
    for (let z = 0.6; z < L; z += m.canopy === 'liner' ? 0.53 * 2 : 0.6) { g.beginPath(); g.moveTo(0, T(z / L)); g.lineTo(W, T(z / L)); g.stroke(); }
    for (const th of [40, 140, 220, 320]) { g.beginPath(); g.moveTo(U(th), 0); g.lineTo(U(th), H); g.stroke(); }
    // GA cowling: air inlets and exhausts
    if (m.engine === 'nose') side(g, (gg, u) => { gg.fillStyle = '#20252c'; poly(gg, [[40, 0.012], [70, 0.014], [70, 0.03], [42, 0.028]], u); poly(gg, [[150, 0.07], [160, 0.07], [160, 0.1], [150, 0.1]], u); });
    // titles and registration (made up)
    const text = (str, th, t, hM, color, font = '700') => side(g, (gg, u) => {
      gg.save(); gg.translate(u(th), T(t)); const mirrored = gg.getTransform().a < 0;
      gg.rotate(mirrored ? Math.PI / 2 : -Math.PI / 2); gg.scale(mt * hM / 100, mu * hM / 100 * (mirrored ? -1 : 1));
      gg.fillStyle = color; gg.font = `${font} 100px system-ui, sans-serif`; gg.textAlign = 'center'; gg.textBaseline = 'middle'; gg.fillText(str, 0, 0); gg.restore();
    });
    if (m.reg) text(m.reg, m.canopy === 'liner' ? 70 : m.canopy === 'cabin' ? 88 : 86, m.canopy === 'liner' ? 0.9 : 0.76, m.canopy === 'liner' ? 0.5 : 0.3, m.livery === 'sunburst' ? dark : m.canopy === 'cabin' ? dark : '#2b3440');
    if (m.title) text(m.title, 58, 0.42, 1.1, accent, '800');
    // shine (roughness): paint glossy, glass smooth, from the glass picture
    const w2 = W / 2, h2 = H / 2, cS = canvas(w2, h2), gs = cS.getContext('2d');
    gs.drawImage(cG, 0, 0, w2, h2);
    const d = gs.getImageData(0, 0, w2, h2);
    for (let i = 0; i < d.data.length; i += 4) d.data[i] = d.data[i + 1] = d.data[i + 2] = lerp(95, 14, d.data[i] / 255);
    gs.putImageData(d, 0, 0);
    return { paint: tex(cP), shine: tex(cS, false) };
  }
  // fin picture: across = round the section (0..0.5 right side TE→LE, 0.5..1 left side LE→TE), down = tip → root
  function finTexture(m) {
    const W = 256, H = 256, c = canvas(W, H), g = c.getContext('2d'), [base, accent, dark] = m.colors;
    const both = fn => { for (const sd of [1, -1]) fn(x => (sd > 0 ? (1 - x) / 2 : (1 + x) / 2) * W, v => (1 - v) * H); };
    g.fillStyle = m.livery === 'tail' ? accent : base; g.fillRect(0, 0, W, H);
    both((X, V) => {
      if (m.livery === 'tail') { g.fillStyle = '#fff'; g.beginPath(); g.ellipse(X(0.42), V(0.55), W * 0.09, H * 0.16, 0, 0, TAU); g.fill(); g.fillStyle = accent; g.beginPath(); g.moveTo(X(0.30), V(0.52)); g.quadraticCurveTo(X(0.42), V(0.72), X(0.54), V(0.52)); g.quadraticCurveTo(X(0.42), V(0.62), X(0.30), V(0.52)); g.fill(); g.fillStyle = dark; g.fillRect(Math.min(X(0), X(1)), V(0.12), W / 2, H * 0.05); }
      else if (m.livery === 'cheat') { g.fillStyle = accent; g.fillRect(Math.min(X(0), X(1)), V(0.72), W / 2, H * 0.12); g.fillStyle = dark; g.fillRect(Math.min(X(0), X(1)), V(0.58), W / 2, H * 0.04); }
      else { g.fillStyle = accent; g.beginPath(); g.moveTo(X(0), V(0.25)); g.lineTo(X(1), V(0.55)); g.lineTo(X(1), V(0.7)); g.lineTo(X(0), V(0.4)); g.fill(); g.fillStyle = dark; g.beginPath(); g.moveTo(X(0), V(0.43)); g.lineTo(X(1), V(0.73)); g.lineTo(X(1), V(0.79)); g.lineTo(X(0), V(0.49)); g.fill(); }
    });
    return tex(c);
  }
  // shared pictures: fan blades, propeller blur, glow, smoke
  const fanTex = (() => { const c = canvas(128, 128), g = c.getContext('2d'); g.fillStyle = '#2a2f36'; g.fillRect(0, 0, 128, 128); g.translate(64, 64); for (let i = 0; i < 24; i++) { g.rotate(TAU / 24); g.fillStyle = i % 2 ? '#9aa3ad' : '#6f7882'; g.beginPath(); g.moveTo(0, 0); g.quadraticCurveTo(30, 18, 64, 10); g.lineTo(64, 18); g.quadraticCurveTo(26, 26, 0, 0); g.fill(); } const t = tex(c); t.userData.shared = true; return t; })();
  const discTex = (() => { const c = canvas(128, 128), g = c.getContext('2d'), r = g.createRadialGradient(64, 64, 6, 64, 64, 64); r.addColorStop(0, 'rgba(20,20,20,.0)'); r.addColorStop(0.25, 'rgba(25,25,25,.55)'); r.addColorStop(0.86, 'rgba(30,30,30,.35)'); r.addColorStop(0.9, 'rgba(240,200,40,.55)'); r.addColorStop(0.97, 'rgba(240,200,40,.35)'); r.addColorStop(1, 'rgba(0,0,0,0)'); g.fillStyle = r; g.fillRect(0, 0, 128, 128); const t = tex(c); t.userData.shared = true; return t; })();
  const glowTex = (() => {
    const c = canvas(64, 64), g = c.getContext('2d'), gr = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    gr.addColorStop(0, 'rgba(255,255,255,1)'); gr.addColorStop(0.2, 'rgba(255,255,255,.8)'); gr.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = gr; g.fillRect(0, 0, 64, 64); const t = new THREE.CanvasTexture(c); t.userData.shared = true; return t;
  })();

  // cockpit frames: patches at a set distance round the eye, by direction (degrees: right of ahead, above level)
  // [left edge, right edge at the bottom, left, right at the top, bottom, top]
  const FRAMES = {
    cabin: { d: 0.6, r: [[-100, 100, -100, 100, -75, -13], [-46, -41, -40, -35, -13, 30], [52, 57, 46, 51, -13, 30], [-100, 100, -100, 100, 27, 80], [-100, -44, -100, -44, -75, -20], [55, 100, 55, 100, -75, -20], [-112, -100, -112, -100, -75, 30], [100, 112, 100, 112, -75, 30], [112, 248, 112, 248, -75, 80]] },
    bubble: { d: 0.7, r: [[-32, 32, -26, 26, -60, -17]] },
    jet: { d: 0.85, r: [[-100, 100, -100, 100, -75, -16], [-44, -38, -40, -34, -16, 20], [20, 26, 18, 24, -16, 20], [64, 70, 58, 64, -16, 20], [-100, 100, -100, 100, 19, 80], [-100, -42, -100, -42, -75, -22], [66, 100, 66, 100, -75, -22], [-80, -76, -80, -76, -22, 20], [82, 86, 82, 86, -22, 20], [100, 260, 100, 260, -75, 80]] },
    liner: { d: 1.0, r: [[-100, 100, -100, 100, -75, -18], [-44, -38, -40, -34, -18, 18], [16, 21, 14, 19, -18, 18], [58, 64, 54, 60, -18, 18], [-100, 100, -100, 100, 17, 80], [-100, -42, -100, -42, -75, -24], [60, 100, 60, 100, -75, -24], [-78, -74, -78, -74, -24, 18], [76, 80, 76, 80, -24, 18], [100, 260, 100, 260, -75, 80]] },
  };
  function cockpitFrame(spec, eye) {
    const pos = [], idx = [];
    for (const [a0, a1, b0, b1, e0, e1] of spec.r) {
      const nA = Math.max(2, Math.ceil(Math.abs(a1 - a0) / 8)), nE = Math.max(2, Math.ceil((e1 - e0) / 8)), base = pos.length / 3;
      for (let j = 0; j <= nE; j++) for (let i = 0; i <= nA; i++) {
        const v = j / nE, el = lerp(e0, e1, v) * DEG, az = lerp(lerp(a0, b0, v), lerp(a1, b1, v), i / nA) * DEG;
        pos.push(eye[0] + spec.d * Math.sin(az) * Math.cos(el), eye[1] + spec.d * Math.sin(el), eye[2] - spec.d * Math.cos(az) * Math.cos(el));
      }
      for (let j = 0; j < nE; j++) for (let i = 0; i < nA; i++) { const a = base + j * (nA + 1) + i; idx.push(a, a + nA + 1, a + 1, a + 1, a + nA + 1, a + nA + 2); }
    }
    const geo = new THREE.BufferGeometry(); geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); geo.setIndex(idx); geo.computeVertexNormals();
    return new THREE.Mesh(geo, new THREE.MeshLambertMaterial({ color: 0x2c3036, emissive: 0x0c0d0f, side: THREE.DoubleSide }));
  }
  function build(def, liv) {
    const set = Array.isArray(liv) ? { colors: liv } : liv || {};
    const m = { ...def.model, colors: set.colors || def.model.colors };
    if (!Array.isArray(liv) && liv) { m.livery = liv.style || m.livery; m.title = liv.title || m.title; m.wingColor = liv.wingColor; }
    const root = new THREE.Group(), parts = { gear: [], lights: {}, wheels: [], props: [], inside: [], outside: [] }, shadow = [];
    const L = m.len, R = m.rad, Q = hq();
    const lv = liveries(m);
    const phys = (o) => Q ? new THREE.MeshPhysicalMaterial({ clearcoat: 0.7, clearcoatRoughness: 0.1, ...o }) : new THREE.MeshStandardMaterial(o);
    const body = phys({ map: lv.paint, roughnessMap: lv.shine, roughness: 1, metalness: 0.05 });
    const paint = phys({ color: m.colors[0], roughness: 0.35, metalness: 0.05 });
    const wingMat = phys({ color: m.wingColor || m.colors[0], roughness: 0.4, metalness: m.wingColor ? 0.25 : 0.05 });
    const cs = phys({ color: new THREE.Color(m.wingColor || m.colors[0]).multiplyScalar(0.94), roughness: 0.45, metalness: 0.05 });
    const accentMat = phys({ color: m.colors[1], roughness: 0.35, metalness: 0.05 });
    const finMat = phys({ map: finTexture(m), roughness: 0.35, metalness: 0.05 });
    const finCs = m.livery === 'tail' ? accentMat : cs;
    const chrome = new THREE.MeshStandardMaterial({ color: 0xd5d9de, metalness: 1, roughness: 0.22 });
    const metal = new THREE.MeshStandardMaterial({ color: 0x8b939c, metalness: 0.8, roughness: 0.4 });
    const dark = new THREE.MeshStandardMaterial({ color: 0x24282e, metalness: 0.2, roughness: 0.6 });
    const tyreMat = new THREE.MeshStandardMaterial({ color: 0x1a1a1b, roughness: 0.92 });
    const glass = new THREE.MeshPhysicalMaterial({ color: 0x1c2a3a, roughness: 0.04, metalness: 0, transparent: true, opacity: 0.42, depthWrite: false, envMapIntensity: 1.6 });
    const add = (mesh, sh = false) => { root.add(mesh); if (sh) shadow.push(mesh); return mesh; };
    // fuselage
    const shape = bodyShape(m), fusGeo = bodyGeo(m, shape);
    add(new THREE.Mesh(fusGeo, body), true);
    // inside view: the cockpit frame round the pilot's eyes (dashboard, windscreen posts, roof, doors)
    const eye = def.eye, frame = cockpitFrame(FRAMES[m.canopy], eye);
    root.add(frame); parts.inside.push(frame);
    if (m.canopy === 'bubble') {
      const can = new THREE.Mesh(new THREE.SphereGeometry(0.5, 32, 16, 0, TAU, 0, Math.PI / 2), glass); can.scale.set(0.86, 0.9, 2.5); can.position.set(0, R * 0.74, 0.12); can.renderOrder = 2; add(can);
      const helmet = new THREE.Mesh(new THREE.SphereGeometry(0.13, 16, 12), new THREE.MeshStandardMaterial({ color: 0xf2f2f2, roughness: 0.3 }));
      helmet.position.set(0, eye[1] + 0.02, eye[2] + 0.08); add(helmet); parts.outside.push(helmet);
      const torso = new THREE.Mesh(new THREE.CylinderGeometry(0.16, 0.2, 0.5, 12), new THREE.MeshStandardMaterial({ color: 0x2b3a55, roughness: 0.8 }));
      torso.position.set(0, eye[1] - 0.33, eye[2] + 0.12); add(torso); parts.outside.push(torso);
    }
    // wings, tail
    const half = m.span / 2, zw = m.wingZ - m.cr * 0.3, [tcR, tcT] = m.tc || [0.14, 0.11];
    const chord = f => m.kink ? (f < m.kink[0] ? lerp(m.cr, m.cr * m.kink[1], f / m.kink[0]) : lerp(m.cr * m.kink[1], m.ct, (f - m.kink[0]) / (1 - m.kink[0]))) : lerp(m.cr, m.ct, f);
    const flapEnd = m.kink ? 0.62 : 0.52;
    for (const s of [1, -1]) {
      const at = f => ({ f, le: [s * f * half, m.wingY + Math.tan(m.dihedral * DEG) * f * half, zw + m.sweep * f], c: chord(f), n: [-s * Math.sin(m.dihedral * DEG), Math.cos(m.dihedral * DEG), 0], tw: (m.washout || 0) * DEG * f, tc: lerp(tcR, tcT, f), m: m.camber || 0 });
      root.add(lifting({ hinge: 0.74, breaks: m.kink ? [m.kink[0]] : [], noTip: !!m.winglet, moving: [[0.1, flapEnd, 'flap', s], [flapEnd + 0.01, 0.95, s > 0 ? 'ailR' : 'ailL', s]], fixed: [[0, 0.1], [0.95, 1]] }, at, { skin: wingMat, cs }, parts, shadow));
      if (m.winglet) { // a blended winglet rising from the tip
        const T0 = at(1), h = m.winglet, P1 = [T0.le[0] + s * h * 0.12, T0.le[1] + h * 0.3, T0.le[2] + T0.c * 0.25], P2 = [T0.le[0] + s * h * 0.22, T0.le[1] + h, T0.le[2] + T0.c * 0.75];
        const n1 = [-s * 0.72, 0.69, 0], n2 = [-s, 0.06, 0];
        const st = [T0, { ...T0, le: P1, c: T0.c * 0.72, n: n1, tw: 0, tc: 0.1, m: 0 }, { ...T0, le: P2, c: T0.c * 0.36, n: n2, tw: 0, tc: 0.08, m: 0 }];
        add(new THREE.Mesh(surface(st, 0, 1), wingMat), true);
      }
      if (m.hasSpoilers !== false && def.hasSpoilers) { // spoiler panels on top of the wing
        for (const [a, b] of [[0.14, 0.34], [0.36, 0.56]]) {
          const st = [at(a), at(b)];
          const rings = st.map(S => { const top = []; for (let i = 0; i <= 6; i++) { const x = lerp(0.52, 0.72, i / 6); top.push(foilPoint(S, x, 1)); } const bot = top.map(p => [p[0] - S.n[0] * 0.012 * S.c, p[1] - S.n[1] * 0.012 * S.c, p[2]]).reverse(); return [...top, ...bot]; });
          const geo = loft(rings), pv = hinged(geo, foilPoint(st[0], 0.52, 1), foilPoint(st[1], 0.52, 1), wingMat, s);
          root.add(pv); (parts.spoiler ??= []).push(pv);
        }
      }
      // tailplane (on top of the fin for a T-tail)
      const ty = m.ttail ? R * 0.6 + m.fin * 0.95 : R * 0.3, tz = m.ttail ? m.tailZ - m.fcr * 0.15 : m.tailZ - m.hcr * 0.6;
      const th = f => ({ f, le: [s * f * m.hspan / 2, ty + Math.tan((m.ttail ? 0 : 3) * DEG) * f * m.hspan / 2, tz + m.hcr * 0.45 * f], c: lerp(m.hcr, m.hct, f), n: [0, 1, 0], tc: 0.1, m: 0 });
      root.add(lifting({ hinge: 0.66, moving: [[0, 0.97, 'elev', s]], fixed: [[0.97, 1]] }, th, { skin: m.ttail ? finMat : paint, cs: m.ttail ? finCs : cs }, parts, shadow));
    }
    const fz = m.tailZ - m.fcr * 0.75, fh = m.fin * (m.ttail ? 1.0 : 1.05);
    const fin = f => ({ f, v: f, le: [0, R * 0.45 + f * fh, fz + m.fcr * 0.6 * f], c: lerp(m.fcr, m.fct, f), n: [1, 0, 0], tc: 0.11, m: 0 });
    root.add(lifting({ hinge: 0.68, noTip: m.ttail, moving: [[0.06, 0.94, 'rudder', 1]], fixed: [[0, 0.06], [0.94, 1]] }, fin, { skin: finMat, cs: finCs }, parts, shadow));
    if (m.canopy === 'liner' || m.canopy === 'jet') { // fillet in front of the fin
      const st = [0, 0.18].map(f => ({ le: [0, R * 0.55 + f * fh, fz - m.fcr * (0.55 - f * 2.4)], c: m.fcr * (1.4 - f * 2), n: [1, 0, 0], tc: 0.05 }));
      add(new THREE.Mesh(surface(st, 0, 1), finMat));
    }
    if (m.belly) { const bf = new THREE.Mesh(new THREE.SphereGeometry(1, 32, 16), body); bf.geometry.attributes.uv.array.fill(0.5); bf.scale.set(R * 0.82, R * 0.48, m.cr * 0.95); bf.position.set(0, m.wingY - R * 0.15, m.wingZ + m.cr * 0.1); add(bf); }
    if (m.strut) for (const s of [1, -1]) { // wing struts (airfoil-shaped tubes)
      const a = [s * R * 0.75, -R * 0.55, m.wingZ + 0.05], b = [s * half * 0.55, m.wingY + Math.tan(m.dihedral * DEG) * half * 0.55 - 0.08, m.wingZ + 0.25];
      const st = [a, b].map(le => ({ le, c: 0.16, n: [0, 1, 0], tc: 0.28 }));
      add(new THREE.Mesh(surface(st, 0, 1), paint), true);
    }
    if (m.kink) for (const s of [1, -1]) for (const f of [0.22, 0.42, 0.62]) { // flap track fairings
      const z0 = zw + m.sweep * f + chord(f) * 0.62, y0 = m.wingY + Math.tan(m.dihedral * DEG) * f * half - chord(f) * 0.04;
      const ft = new THREE.Mesh(lathe([[0.01, 0], [0.16, 0.4], [0.2, 1.2], [0.14, 2.0], [0.01, 2.6]].map(([r, z]) => [r * chord(f) / 3.5, z * chord(f) / 3.5]), [s * f * half, y0, z0], 10), wingMat);
      add(ft);
    }
    // engines
    if (m.engine === 'nose') {
      const rs = R * 0.36, z0 = -L / 2 + 0.02;
      add(new THREE.Mesh(lathe([[rs, 0], [rs * 0.96, -rs * 0.5], [rs * 0.78, -rs * 1.15], [rs * 0.45, -rs * 1.7], [0.01, -rs * 2.05]], [0, -0.12 * R, z0], 20), accentMat));
      const pr = m.prop, prop = new THREE.Group(); prop.position.set(0, -0.12 * R, z0 - rs * 0.6);
      const blades = [];
      for (let b = 0; b < pr.n; b++) {
        const st = []; for (let i = 0; i <= 6; i++) {
          const r = lerp(rs * 0.6, pr.r, i / 6), beta = Math.atan(pr.pitch / (TAU * r)), c = pr.r * (0.1 + 0.07 * Math.sin(Math.PI * Math.min(1, i / 6 + 0.15))) * (i === 6 ? 0.75 : 1);
          st.push({ r, beta, c });
        }
        const ring = foilRing(0, 1, 6), rings = st.map(({ r, beta, c }) => ring.map(([x, sd]) => { const [yu, yl] = foilY(x, 0.09, 0.03, 0.4), y = (sd > 0 ? yu : yl) * c, X = (x - 0.35) * c; return [X * Math.cos(beta) + y * Math.sin(beta), r, -X * Math.sin(beta) + y * Math.cos(beta)]; }));
        const geo = loft(rings), col = [], P = geo.attributes.position;
        for (let i = 0; i < P.count; i++) { const tip = Math.hypot(P.getX(i), P.getY(i)) > pr.r * 0.9; col.push(...(tip ? [0.95, 0.75, 0.1] : [0.08, 0.08, 0.09])); }
        geo.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
        const bl = new THREE.Mesh(geo, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.5, metalness: 0.3 })); bl.rotation.z = b * TAU / pr.n; prop.add(bl); blades.push(bl);
      }
      const disc = new THREE.Mesh(new THREE.CircleGeometry(pr.r, 40), new THREE.MeshBasicMaterial({ map: discTex, transparent: true, opacity: 0, depthWrite: false, side: THREE.DoubleSide }));
      disc.visible = false; prop.add(disc); prop.userData.disc = disc; prop.userData.blades = blades;
      root.add(prop); parts.props.push(prop);
      for (const s of [1, -1]) { const ex = new THREE.Mesh(new THREE.CylinderGeometry(0.035, 0.035, 0.22, 8), dark); ex.position.set(s * R * 0.45, -R * 0.75, -L / 2 + L * 0.13); ex.rotation.x = 0.5; add(ex); }
    } else {
      const spots = m.engine === 'rear' ? [[R * 1.45, R * 0.35, L * 0.22], [-R * 1.45, R * 0.35, L * 0.22]] : [[m.span * 0.17, m.wingY - R * 0.55, m.wingZ - m.cr * 0.55], [-m.span * 0.17, m.wingY - R * 0.55, m.wingZ - m.cr * 0.55]];
      const er = m.engine === 'rear' ? R * 0.42 : R * 0.48, el = m.engine === 'rear' ? R * 2.6 : R * 2.0;
      parts.fans = []; parts.exhausts = [];
      for (const [x, y, z] of spots) {
        const z0 = z - el / 2, P = (r, f) => [r * er, z0 + f * el];
        add(new THREE.Mesh(lathe([P(0.8, 0.26), P(0.84, 0.1), P(0.9, 0.02), P(0.97, 0), P(1.02, 0.04), P(1.05, 0.14), P(1.05, 0.38), P(1.0, 0.6), P(0.9, 0.82), P(0.8, 0.97), P(0.77, 1), P(0.74, 0.97)], [x, y, 0], 32), paint), true);
        const fan = new THREE.Mesh(new THREE.CircleGeometry(er * 0.8, 32), new THREE.MeshStandardMaterial({ map: fanTex, metalness: 0.6, roughness: 0.4 }));
        fan.position.set(x, y, z0 + el * 0.26); fan.rotation.y = Math.PI; add(fan); parts.fans.push(fan);
        add(new THREE.Mesh(lathe([[er * 0.24, z0 + el * 0.26], [er * 0.2, z0 + el * 0.18], [er * 0.1, z0 + el * 0.12], [0.005, z0 + el * 0.09]], [x, y, 0], 16), new THREE.MeshStandardMaterial({ color: 0xe8eaed, metalness: 0.5, roughness: 0.3 })));
        add(new THREE.Mesh(lathe([[er * 0.5, z0 + el * 0.9], [er * 0.45, z0 + el * 1.04], [er * 0.25, z0 + el * 1.16], [0.005, z0 + el * 1.22]], [x, y, 0], 16), metal));
        const exh = new THREE.Mesh(new THREE.CircleGeometry(er * 0.74, 24), dark); exh.position.set(x, y, z0 + el * 0.97); add(exh);
        parts.exhausts.push(new THREE.Vector3(x, y, z0 + el * 1.25));
        if (m.engine === 'wing') { // pylon up to the wing
          const f = Math.abs(x) / half, wy = m.wingY + Math.tan(m.dihedral * DEG) * f * half;
          const st = [{ le: [x, y + er * 0.8, z0 + el * 0.2], c: el * 0.85, n: [1, 0, 0], tc: 0.1 }, { le: [x, wy, zw + m.sweep * f - 0.2], c: chord(f) * 0.85, n: [1, 0, 0], tc: 0.1 }];
          add(new THREE.Mesh(surface(st, 0, 1), paint));
        } else {
          const sx = Math.sign(x), st = [{ le: [sx * R * 0.6, y, z0 + el * 0.25], c: el * 0.55, n: [0, 1, 0], tc: 0.14 }, { le: [x - sx * er * 0.7, y, z0 + el * 0.3], c: el * 0.5, n: [0, 1, 0], tc: 0.14 }];
          add(new THREE.Mesh(surface(st, 0, 1), paint));
        }
      }
    }
    // landing gear: each leg turns about its top to fold away
    const wheel = (r, w) => {
      const g = new THREE.Group();
      g.add(new THREE.Mesh(lathe([[r * 0.6, -w / 2], [r * 0.9, -w / 2], [r * 0.98, -w * 0.38], [r, -w * 0.12], [r, w * 0.12], [r * 0.98, w * 0.38], [r * 0.9, w / 2], [r * 0.6, w / 2]], [0, 0, 0], 20, 'x'), tyreMat));
      g.add(new THREE.Mesh(lathe([[r * 0.6, -w * 0.42], [r * 0.3, -w * 0.46], [r * 0.12, -w * 0.5], [r * 0.12, w * 0.5], [r * 0.3, w * 0.46], [r * 0.6, w * 0.42]], [0, 0, 0], 16, 'x'), metal));
      g.userData.r = r; parts.wheels.push(g); return g;
    };
    const rod = (a, b, r, mat) => { const d = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]), len = d.length(), c = new THREE.Mesh(new THREE.CylinderGeometry(r, r, len, 10), mat); c.position.set((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2); c.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), d.normalize()); return c; };
    const wr = def.wheelR, legs = [[...def.nose, 0.8, true], [...def.main, 1, false], [-def.main[0], def.main[1], def.main[2], 1, false]];
    for (const [x, y, z, k, isNose] of legs) {
      const leg = new THREE.Group(), r = wr * k, side = Math.sign(x) || 1;
      const topY = isNose ? shape(clamp((z + L / 2) / L, 0, 1)).cy - shape(clamp((z + L / 2) / L, 0, 1)).bot * 0.85 : m.wingY < 0 ? m.wingY - 0.05 : -R * 0.8;
      const topX = isNose ? 0 : m.canopy === 'cabin' || m.canopy === 'bubble' ? side * R * 0.55 : x;
      leg.position.set(topX, topY, z);
      const hub = [x - topX, y + r - topY, 0];
      const pair = def.id === 'liner' ? [-0.55, 0.55] : isNose && def.id === 'bizjet' ? [-0.5, 0.5] : [0];
      if (m.pants) { // spring legs and wheel fairings
        leg.add(rod([0, 0, 0], hub, isNose ? r * 0.12 : r * 0.13, isNose ? chrome : paint));
        const w = wheel(r, r * 0.65); w.position.set(...hub); leg.add(w);
        const pant = new THREE.Mesh(lathe([[0.02, -1.5], [0.55, -1.1], [0.75, -0.3], [0.7, 0.5], [0.45, 1.3], [0.02, 1.9]].map(([q, a]) => [q * r * 1.05, a * r]), [0, 0, 0], 16), isNose ? accentMat : paint);
        pant.scale.set(0.62, 1.15, 1); pant.position.set(hub[0], hub[1] + r * 0.15, 0); leg.add(pant);
      } else {
        const oleo = [hub[0], hub[1] + r * 0.6, 0];
        leg.add(rod([0, 0, 0], [oleo[0], oleo[1] * 0.45, 0], r * 0.17, metal), rod([oleo[0], oleo[1] * 0.45, 0], oleo, r * 0.11, chrome));
        leg.add(rod([oleo[0], oleo[1], 0], [hub[0], hub[1], 0], r * 0.1, metal));
        for (const o of pair) { const w = wheel(r, r * 0.62); w.position.set(hub[0] + o * r * 1.3, hub[1], 0); leg.add(w); }
        if (pair.length > 1) leg.add(rod([hub[0] - r * 0.8, hub[1], 0], [hub[0] + r * 0.8, hub[1], 0], r * 0.08, metal));
        if (!isNose) { const door = new THREE.Mesh(new THREE.BoxGeometry(0.03, Math.abs(oleo[1]) * 0.8, r * 1.8), paint); door.position.set(hub[0] + side * r * 0.9, oleo[1] * 0.5, 0); leg.add(door); }
        if (isNose) { const tl = new THREE.Mesh(new THREE.SphereGeometry(r * 0.12, 8, 6), new THREE.MeshBasicMaterial({ color: 0xfff6d8 })); tl.position.set(0, oleo[1] * 0.6, -r * 0.2); leg.add(tl); }
      }
      root.add(leg); parts.gear.push(leg);
    }
    // small things: antennas, beacon domes, pitot
    for (const [y, z, h] of [[1, L * 0.05, 1], [-1, L * 0.12, 0.8]]) {
      const t = clamp((z + L / 2) / L, 0, 1), sh = shape(t), yy = sh.cy + (y > 0 ? sh.top : -sh.bot);
      const st = [{ le: [0, yy - y * 0.05, z], c: 0.2 + L * 0.004, n: [1, 0, 0], tc: 0.12 }, { le: [0, yy + y * (0.18 + L * 0.006) * h, z + 0.12 + L * 0.003], c: 0.08 + L * 0.002, n: [1, 0, 0], tc: 0.12 }];
      add(new THREE.Mesh(surface(st, 0, 1), dark));
    }
    // lights: nav (red left, green right, white tail), strobes, beacon, landing light
    const glow = (color, size) => { const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: glowTex, color, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, fog: false })); s.scale.setScalar(size); s.userData.size = size; return s; };
    const tipY = m.wingY + Math.tan(m.dihedral * DEG) * m.span / 2, tipZ = m.wingZ - m.cr * 0.3 + m.sweep + m.ct * 0.3;
    parts.lights.red = glow(0xff2020, 0.7 + L * 0.012); parts.lights.red.position.set(-m.span / 2 - 0.1, tipY, tipZ); root.add(parts.lights.red);
    parts.lights.green = glow(0x20ff40, 0.7 + L * 0.012); parts.lights.green.position.set(m.span / 2 + 0.1, tipY, tipZ); root.add(parts.lights.green);
    parts.lights.tail = glow(0xffffff, 0.6 + L * 0.012); parts.lights.tail.position.set(0, R * 0.3, L / 2); root.add(parts.lights.tail);
    parts.lights.strobes = [glow(0xffffff, 2.5 + L * 0.04), glow(0xffffff, 2.5 + L * 0.04)];
    parts.lights.strobes[0].position.copy(parts.lights.red.position); parts.lights.strobes[1].position.copy(parts.lights.green.position);
    root.add(...parts.lights.strobes);
    const ga = m.engine === 'nose', bp = ga ? [0, R * 0.45 + fh + 0.04, fz + m.fcr * 0.6 + m.fct * 0.35] : [0, shape(0.5).top + shape(0.5).cy, L * 0.02];
    parts.lights.beacon = glow(0xff3010, 1.2 + L * 0.025); parts.lights.beacon.position.set(bp[0], bp[1] + 0.08, bp[2]); root.add(parts.lights.beacon);
    const dome = new THREE.Mesh(new THREE.SphereGeometry(0.06 + L * 0.002, 10, 6, 0, TAU, 0, Math.PI / 2), new THREE.MeshStandardMaterial({ color: 0xaa1a10, roughness: 0.2, emissive: 0x330000 })); dome.position.set(bp[0], bp[1] - 0.01, bp[2]); add(dome);
    parts.lights.landing = glow(0xfff4d0, 1.6 + L * 0.05); parts.lights.landing.position.set(0, -R * 0.4, -L / 2 - 0.3); root.add(parts.lights.landing);
    parts.outside.push(parts.lights.beacon, parts.lights.landing);
    root.traverse(o => { if (o.isMesh) { o.castShadow = false; o.receiveShadow = false; } });
    for (const o of parts.inside) o.visible = false;
    // the shadow on the ground: the main shapes flattened along the sunlight
    const shMat = new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.3, depthWrite: false, stencilWrite: true, stencilRef: 1, stencilFunc: THREE.NotEqualStencilFunc, stencilZPass: THREE.ReplaceStencilOp, fog: true });
    parts.shadow = shadow.map(src => { const sm = new THREE.Mesh(src.geometry, shMat); sm.matrixAutoUpdate = false; sm.frustumCulled = false; sm.renderOrder = 3; sm.userData.src = src; sm.visible = false; root.add(sm); return sm; });
    parts.shadowMat = shMat;
    { const sh = shape(0.985); parts.tail = new THREE.Vector3(0, sh.cy, L * 0.49 + 0.3); }
    parts.cockpit = on => { if (parts.inCockpit === on) return; parts.inCockpit = on; for (const o of parts.inside) o.visible = on; for (const o of parts.outside) o.visible = !on; };
    return { root, parts };
  }

  // ---- each frame ----
  // nav lights, strobes, beacon and landing light: small by day, brighter and larger at night
  const LQ = new THREE.Quaternion(), LV = new THREE.Vector3();
  function lights(root, parts, on, t, ground, engine, low) {
    const L = parts.lights, night = Env.night;
    const vis = (s, v, base = 0.25, grow = 0.6) => { s.visible = v > 0.01; s.material.opacity = Math.min(1, v * (base + night)); s.scale.setScalar(s.userData.size * (1 - grow + grow * night)); };
    vis(L.red, on ? 1 : 0); vis(L.green, on ? 1 : 0); vis(L.tail, on ? 1 : 0);
    const strobe = on && !ground && ((t % 1.2) < 0.06 || ((t + 0.15) % 1.2) < 0.06) ? 1 : 0;
    vis(L.strobes[0], strobe, 0.8, 0.5); vis(L.strobes[1], strobe, 0.8, 0.5);
    vis(L.beacon, engine && (t % 1) < 0.12 ? 1 : 0, 0.5);
    // the landing light shines forward: bright when you look at it from ahead, a small spot from the side
    const face = smooth(0.3, 0.95, -LV.copy(camera.position).sub(root.position).applyQuaternion(LQ.copy(root.quaternion).invert()).normalize().z);
    vis(L.landing, on && low ? 0.08 + 0.92 * face : 0, 0.15);
    L.landing.scale.multiplyScalar(0.3 + 0.7 * face);
    if (parts.inCockpit) L.beacon.visible = L.landing.visible = false; // they would shine into the windscreen
  }
  function spin(parts, rpm, dt) {
    for (const pr of parts.props) {
      pr.rotation.z -= rpm / 60 * TAU * dt * 0.97;
      const u = pr.userData, k = smooth(650, 1500, rpm);
      if (u.disc) { u.disc.visible = k > 0.02; u.disc.material.opacity = 0.75 * k; for (const b of u.blades) b.visible = k < 0.9; }
    }
  }
  // ground shadow: a flat copy of the plane on the ground below it, along the sun's rays
  const SM = new THREE.Matrix4(), RI = new THREE.Matrix4(), gp = new THREE.Vector3(), gn = new THREE.Vector3(), t1 = new THREE.Vector3(), t2 = new THREE.Vector3(), gTmp = { lat: 0, lon: 0, h: 0 }, hTmp = { h: 0, water: false, z: 0 };
  function shadow(root, parts, groundH, onRunway, size) {
    const sun = Env.sunDir, g = Frame.toGeo(root.position, gTmp);
    if (groundH == null) groundH = Math.max(0, Terrain.heightAt(g.lat, g.lon, hTmp).h);
    const agl = g.h - groundH;
    const k = 0.5 * smooth(3, 14, Env.sunEl) * (sunLight.intensity / 2.4) * (1 - smooth(size * 0.6, size * 3 + 40, agl));
    const on = k > 0.01 && root.visible;
    for (const s of parts.shadow) s.visible = on;
    if (!on) return;
    Frame.fromGeo(g.lat, g.lon, groundH, gp); Frame.upAt(gp, gn);
    if (!onRunway) { // follow the slope of the ground
      const e = 6 + size * 0.3; t1.set(e, 0, 0).add(gp); t2.set(0, 0, -e).add(gp);
      const a = Frame.toGeo(t1, { lat: 0, lon: 0, h: 0 }), b = Frame.toGeo(t2, { lat: 0, lon: 0, h: 0 });
      Frame.fromGeo(a.lat, a.lon, Terrain.heightAt(a.lat, a.lon, hTmp).h, t1); Frame.fromGeo(b.lat, b.lon, Terrain.heightAt(b.lat, b.lon, hTmp).h, t2);
      t1.sub(gp); t2.sub(gp); const n = t1.clone().cross(t2).normalize(); if (n.dot(gn) > 0.7) gn.copy(n);
    }
    gp.addScaledVector(gn, 0.12 + Math.min(1.5, agl * 0.002));
    const l = sun, kk = gn.dot(l); if (kk < 0.08) { for (const s of parts.shadow) s.visible = false; return; }
    const c = gn.dot(gp), e = SM.elements;
    // rows: x' = x - l (n·x - c) / (n·l)
    SM.set(1 - l.x * gn.x / kk, -l.x * gn.y / kk, -l.x * gn.z / kk, l.x * c / kk,
      -l.y * gn.x / kk, 1 - l.y * gn.y / kk, -l.y * gn.z / kk, l.y * c / kk,
      -l.z * gn.x / kk, -l.z * gn.y / kk, 1 - l.z * gn.z / kk, l.z * c / kk, 0, 0, 0, 1);
    root.updateMatrixWorld(true);
    RI.copy(root.matrixWorld).invert();
    for (const s of parts.shadow) { s.matrix.multiplyMatrices(RI, SM).multiply(s.userData.src.matrixWorld); s.matrixWorldNeedsUpdate = true; }
    parts.shadowMat.opacity = k;
  }
  function dispose(root) {
    const seen = new Set();
    root.traverse(o => {
      if (o.geometry && !seen.has(o.geometry)) { seen.add(o.geometry); o.geometry.dispose(); }
      const mt = o.material; if (!mt || seen.has(mt)) return; seen.add(mt);
      for (const k of ['map', 'roughnessMap', 'alphaMap']) if (mt[k] && !mt[k].userData.shared) mt[k].dispose();
      mt.dispose();
    });
  }
  return { build, spin, shadow, lights, dispose, glowTex };
})();

// Reflections on the planes: a small picture of the sky all round, renewed as the light changes
const PlaneEnv = (() => {
  const s = new THREE.Scene(), u = { zenith: { value: new THREE.Color() }, horizon: { value: new THREE.Color() }, ground: { value: new THREE.Color() } };
  s.add(new THREE.Mesh(new THREE.SphereGeometry(10, 32, 16), new THREE.ShaderMaterial({
    uniforms: u, side: THREE.BackSide, depthWrite: false,
    vertexShader: 'varying vec3 vD; void main(){ vD = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: 'uniform vec3 zenith, horizon, ground; varying vec3 vD; void main(){ float h = normalize(vD).y; vec3 c = h > 0.0 ? mix(horizon, zenith, pow(h, 0.6)) : mix(horizon * 0.6, ground, smoothstep(0.0, 0.25, -h)); gl_FragColor = vec4(c, 1.0); }',
  })));
  let pm = null, rt = null, last = { el: 99, t: -1e9, c: 0 };
  function update(time) {
    const z = skyMat.uniforms.zenith.value, h = skyMat.uniforms.horizon.value, c = z.r + z.g * 3 + h.b * 7;
    if (rt && Math.abs(Env.sunEl - last.el) < 0.8 && Math.abs(c - last.c) < 0.03 && time - last.t < 120) return;
    last = { el: Env.sunEl, t: time, c };
    u.zenith.value.copy(z); u.horizon.value.copy(h);
    const day = smooth(-6, 10, Env.sunEl);
    u.ground.value.setRGB(0.09, 0.095, 0.075).multiplyScalar(0.1 + 0.9 * day);
    pm ??= new THREE.PMREMGenerator(renderer);
    const old = rt; rt = pm.fromScene(s, 0.02, 0.1, 100); scene.environment = rt.texture; old?.dispose();
  }
  return { update };
})();

// ---- smoke and trails: tyre smoke on touchdown, contrails up high, airshow smoke ----
// The puffs live in the scene's local frame, as camera-facing quads drawn in one call.
const PlaneFX = (() => {
  const N = 8000, S = 11, col = new Float32Array(N * 4); // per puff: age, life, size0, size1, alpha, shade, drag, fade-in, spacing, spin, spread time
  const pos = new Float32Array(N * 3), vel = new Float32Array(N * 3), info = new Float32Array(N * S);
  let head = 0, live = 0;
  const geo = new THREE.InstancedBufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute([-0.5, -0.5, 0, 0.5, -0.5, 0, 0.5, 0.5, 0, -0.5, 0.5, 0], 3));
  geo.setIndex([0, 1, 2, 0, 2, 3]);
  const iPos = new THREE.InstancedBufferAttribute(new Float32Array(N * 3), 3), iDat = new THREE.InstancedBufferAttribute(new Float32Array(N * 4), 4);
  const iCol = new THREE.InstancedBufferAttribute(new Float32Array(N * 4), 4);
  iPos.setUsage(THREE.DynamicDrawUsage); iDat.setUsage(THREE.DynamicDrawUsage); iCol.setUsage(THREE.DynamicDrawUsage);
  geo.setAttribute('iPos', iPos); geo.setAttribute('iDat', iDat); geo.setAttribute('iCol', iCol); geo.instanceCount = 0;
  const mat = new THREE.ShaderMaterial({
    uniforms: THREE.UniformsUtils.merge([THREE.UniformsLib.fog, { map: { value: null }, lit: { value: new THREE.Color(1, 1, 1) } }]),
    vertexShader: `#include <common>
#include <fog_pars_vertex>
#include <logdepthbuf_pars_vertex>
attribute vec3 iPos; attribute vec4 iDat; attribute vec4 iCol; varying vec2 vUv; varying float vA; varying vec4 vC;
void main() {
  vUv = position.xy + 0.5; vA = iDat.y; vC = iCol;
  float c = cos(iDat.w), s = sin(iDat.w);
  vec4 mvPosition = modelViewMatrix * vec4(iPos, 1.0);
  mvPosition.xy += mat2(c, s, -s, c) * position.xy * iDat.x;
  gl_Position = projectionMatrix * mvPosition;
  #include <logdepthbuf_vertex>
  #include <fog_vertex>
}`,
    fragmentShader: `#include <common>
#include <fog_pars_fragment>
#include <logdepthbuf_pars_fragment>
uniform sampler2D map; uniform vec3 lit; varying vec2 vUv; varying float vA; varying vec4 vC;
void main() {
  #include <logdepthbuf_fragment>
  vec4 t = texture2D(map, vUv);
  gl_FragColor = vec4(mix(lit * vC.rgb * (0.9 + 0.1 * t.r), vC.rgb, vC.a), t.a * vA);
  #include <colorspace_fragment>
  #include <fog_fragment>
}`,
    transparent: true, depthWrite: false, fog: true,
  });
  mat.uniforms.map.value = puffTex[2];
  const mesh = new THREE.Mesh(geo, mat); mesh.frustumCulled = false; mesh.renderOrder = 4; mesh.visible = false; mesh.name = 'smoke';
  scene.add(mesh);

  const WHITE = [1, 1, 1, 0];
  function emit(x, y, z, vx, vy, vz, o, age = 0) {
    const i = head; head = (head + 1) % N;
    pos[i * 3] = x; pos[i * 3 + 1] = y; pos[i * 3 + 2] = z; vel[i * 3] = vx; vel[i * 3 + 1] = vy; vel[i * 3 + 2] = vz;
    const f = info.subarray(i * S, i * S + S);
    f[0] = age; f[1] = o.life; f[2] = o.s0; f[3] = o.s1; f[4] = o.a; f[5] = o.shade ?? 1; f[6] = o.drag ?? 1; f[7] = o.fin ?? 0.05; f[8] = (o.sp ?? 0) * (o.dens ?? 1.8); f[9] = Math.random() * 6.2832; f[10] = o.tau ?? 2;
    const c = o.col || WHITE; col[i * 4] = c[0]; col[i * 4 + 1] = c[1]; col[i * 4 + 2] = c[2]; col[i * 4 + 3] = c[3];
  }
  const rnd = s => (Math.random() * 2 - 1) * s;
  // a steady trail from one point on the plane: puffs every o.sp metres along the path flown
  const W = new THREE.Vector3();
  function trail(pl, key, local, k, o, dt) {
    const T = pl._trails ??= {};
    W.copy(local).applyQuaternion(pl.quat).add(pl.pos);
    let t = T[key];
    if (!t || k <= 0.01 || dt <= 0) { if (k > 0.01) T[key] = { p: W.clone(), carry: 0 }; else delete T[key]; return; }
    const dx = W.x - t.p.x, dy = W.y - t.p.y, dz = W.z - t.p.z, len = Math.hypot(dx, dy, dz);
    if (len > 2000) { t.p.copy(W); t.carry = 0; return; } // a jump (new flight, slew): start again
    let s = o.sp - t.carry, n = 0;
    for (; s <= len && n < 600; s += o.sp, n++) {
      const f = s / len, v = pl.vel;
      emit(t.p.x + dx * f, t.p.y + dy * f, t.p.z + dz * f, v.x * o.carry + rnd(o.jit), v.y * o.carry + rnd(o.jit) + (o.rise || 0), v.z * o.carry + rnd(o.jit), { ...o, a: o.a * k }, dt * (1 - f));
    }
    t.carry = (t.carry + len) % o.sp; t.p.copy(W);
  }
  const CONTRAIL = { life: 30, s1: 40, a: 0.5, shade: 1, drag: 2, fin: 0.3, carry: 0, jit: 0.25, sp: 3, tau: 14 };
  const SMOKE = { life: 28, s0: 1.3, s1: 10, a: 0.75, shade: 1, drag: 1.5, fin: 0.04, carry: 0.12, jit: 0.8, sp: 0.9, rise: 0.15, tau: 3 };
  const TYRE = { life: 4, s0: 0.9, a: 0.85, dens: 4, shade: 0.9, drag: 1.6, fin: 0.03, carry: 0.25, jit: 1.1, sp: 0.45, rise: 1.1, tau: 0.8 };

  const VAPOUR = { life: 5, s0: 0.5, s1: 3.2, a: 0.55, shade: 1, drag: 1.2, fin: 0.1, carry: 0.02, jit: 0.15, sp: 0.5, tau: 1.2 };
  const DUST = { life: 3.2, s0: 0.8, s1: 5, a: 0.5, drag: 1.4, fin: 0.05, carry: 0.2, jit: 1.4, sp: 0.5, rise: 0.9, tau: 0.9, col: [0.62, 0.52, 0.4, 0] };
  const SPRAY = { life: 2.4, s0: 0.6, s1: 4.2, a: 0.7, drag: 1.3, fin: 0.03, carry: 0.15, jit: 1.8, sp: 0.4, rise: 2.4, tau: 0.6, col: [0.95, 0.98, 1, 0] };
  const SPARK = { life: 0.85, s0: 0.42, s1: 0.2, a: 1, drag: 0.6, fin: 0, tau: 0.3, col: [1, 0.62, 0.18, 1] };
  // sparks fly back from a part of the plane that scrapes the ground
  const SV = new THREE.Vector3();
  function sparks(pl, h, speed) {
    SV.copy(h.r).applyQuaternion(pl.quat).add(pl.pos);
    const n = Math.min(14, Math.ceil(speed * 0.12));
    for (let i = 0; i < n; i++) emit(SV.x + rnd(0.3), SV.y + rnd(0.05), SV.z + rnd(0.3), pl.vel.x * 0.5 + rnd(4), 1 + Math.random() * 3.5, pl.vel.z * 0.5 + rnd(4), SPARK);
  }

  // a wheel touched down: smoke for a moment, more for a fast or firm landing
  function touchdown(pl, w, gs, vs) {
    const k = smooth(14, 45, gs) * (0.55 + 0.45 * smooth(0.4, 2.5, -vs));
    if (k > 0.02 && !w.water) w.smoke = { t: 0.6, k };
  }

  function plane(pl, dt) {
    const p = pl.parts, d = pl.d, M = pl.def.model;
    if (p.exhausts) {
      const k = pl.engineOn ? smooth(7600, 8800, d.alt) * smooth(35, 70, pl.n1 || 0) : 0;
      const o = { ...CONTRAIL, s0: 2 + M.rad };
      p.exhausts.forEach((e, i) => trail(pl, 'c' + i, e, k, o, dt));
    }
    if (p.tail) trail(pl, 'smoke', p.tail, pl.smoke && !pl.onGround ? 1 : 0, SMOKE, dt);
    // wingtip vapour in a hard turn: the air is squeezed over the wing
    if (p.lights && !pl.onGround) {
      const g = d.g || 1, lim = pl.def.gLimit, k = smooth(Math.max(1.8, 0.42 * lim), Math.max(2.6, 0.75 * lim), g) * smooth(30, 70, d.ias);
      trail(pl, 'v0', p.lights.red.position, k, VAPOUR, dt); trail(pl, 'v1', p.lights.green.position, k, VAPOUR, dt);
    }
    // dust off the grass and spray off the water
    pl.wheels.forEach((w, i) => {
      const ground = pl.onGround && w.hit && (w.water || !w.onRunway) && d.gs > 5;
      trail(pl, 'd' + i, w.r, ground ? smooth(5, 28, d.gs) : 0, w.water ? { ...SPRAY, s1: 3 + M.len * 0.08 } : DUST, dt);
    });
    for (const w of pl.wheels) {
      const s = w.smoke; if (!s) continue;
      const o = { ...TYRE, s1: 3 + M.len * 0.07, a: TYRE.a * s.k };
      trail(pl, 'w' + pl.wheels.indexOf(w), w.r, 1, o, dt);
      s.t -= dt; if (s.t <= 0) { w.smoke = null; trail(pl, 'w' + pl.wheels.indexOf(w), w.r, 0, o, dt); }
    }
    update(dt);
  }

  function update(dt) {
    const P = iPos.array, D = iDat.array, C = iCol.array;
    let m = 0;
    for (let i = 0; i < N; i++) {
      const j = i * S; if (info[j + 1] <= 0) continue;
      const age = info[j] += dt, life = info[j + 1];
      if (age >= life) { info[j + 1] = 0; continue; }
      const g = Math.exp(-info[j + 6] * dt), i3 = i * 3;
      vel[i3] *= g; vel[i3 + 1] *= g; vel[i3 + 2] *= g;
      pos[i3] += vel[i3] * dt; pos[i3 + 1] += vel[i3 + 1] * dt; pos[i3 + 2] += vel[i3 + 2] * dt;
      const k = age / life, grow = 1 - Math.exp(-age / info[j + 10]), size = info[j + 2] + (info[j + 3] - info[j + 2]) * grow, sp = info[j + 8];
      // overlapping puffs along a trail: thinner as they spread, so the trail keeps an even look
      const a = info[j + 4] * smooth(0, info[j + 7], age) * Math.pow(1 - k, 1.4) * (sp ? Math.min(1, sp / size) : 1);
      P[m * 3] = pos[i3]; P[m * 3 + 1] = pos[i3 + 1]; P[m * 3 + 2] = pos[i3 + 2];
      D[m * 4] = size; D[m * 4 + 1] = a; D[m * 4 + 2] = info[j + 5]; D[m * 4 + 3] = info[j + 9] + age * 0.05;
      C[m * 4] = col[i * 4]; C[m * 4 + 1] = col[i * 4 + 1]; C[m * 4 + 2] = col[i * 4 + 2]; C[m * 4 + 3] = col[i * 4 + 3];
      m++;
    }
    live = m; geo.instanceCount = m; mesh.visible = m > 0;
    if (m) {
      iPos.clearUpdateRanges?.(); iPos.addUpdateRange?.(0, m * 3); iPos.needsUpdate = true;
      iDat.clearUpdateRanges?.(); iDat.addUpdateRange?.(0, m * 4); iDat.needsUpdate = true;
      iCol.clearUpdateRanges?.(); iCol.addUpdateRange?.(0, m * 4); iCol.needsUpdate = true;
      mat.uniforms.lit.value.copy(cloudMats[0].color).multiplyScalar(1.1);
    }
  }
  function clear() { info.fill(0); live = 0; geo.instanceCount = 0; mesh.visible = false; }
  Events.on('rebase', xf => {
    for (let i = 0; i < N; i++) if (info[i * S + 1] > 0) {
      W.fromArray(pos, i * 3); xf.point(W); W.toArray(pos, i * 3);
      W.fromArray(vel, i * 3); xf.dir(W); W.toArray(vel, i * 3);
    }
    const pl = typeof Game !== 'undefined' && Game.plane;
    if (pl && pl._trails) for (const t of Object.values(pl._trails)) xf.point(t.p);
  });
  return { plane, touchdown, sparks, update, clear, get live() { return live; } };
})();
