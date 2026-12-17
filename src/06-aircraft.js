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
    eye: [-0.28, 0.62, -0.55], len: 8.3, approachFlaps: 3, takeoffFlaps: 1, cruiseAlt: 1500,
    model: { len: 8.3, rad: 0.62, wingY: 0.95, wingZ: -0.35, span: 11, cr: 1.6, ct: 1.15, sweep: 0.05, dihedral: 1.7, thick: 0.16, high: true,
      tailZ: 3.3, hspan: 3.4, hcr: 1.1, hct: 0.75, fin: 1.6, fcr: 1.4, fct: 0.85, engine: 'nose', canopy: 'cabin', strut: true,
      colors: ['#f4f5f7', '#c62828', '#1d3557'], livery: 'stripe' },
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
    eye: [0, 0.52, 0.2], len: 6.9, approachFlaps: 1, takeoffFlaps: 0, cruiseAlt: 1200,
    model: { len: 6.9, rad: 0.55, wingY: -0.3, wingZ: -0.5, span: 7.5, cr: 1.95, ct: 1.15, sweep: 0.15, dihedral: 0, thick: 0.2, high: false,
      tailZ: 2.85, hspan: 3.0, hcr: 1.0, hct: 0.7, fin: 1.3, fcr: 1.3, fct: 0.8, engine: 'nose', canopy: 'bubble',
      colors: ['#ffd23f', '#e63946', '#14213d'], livery: 'sunburst' },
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
    eye: [-0.45, 0.55, -5.0], len: 15.5, approachFlaps: 3, takeoffFlaps: 1, cruiseAlt: 9000,
    model: { len: 15.5, rad: 0.95, wingY: -0.55, wingZ: 0.6, span: 15.6, cr: 3.0, ct: 1.2, sweep: 1.6, dihedral: 3, thick: 0.3, high: false,
      tailZ: 6.6, hspan: 5.6, hcr: 1.6, hct: 0.9, fin: 2.6, fcr: 2.6, fct: 1.6, ttail: true, engine: 'rear', canopy: 'jet',
      colors: ['#f6f7f9', '#1b4f9c', '#0d2240'], livery: 'cheat' },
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
    eye: [-0.55, 1.15, -15.9], len: 37.6, approachFlaps: 5, takeoffFlaps: 2, cruiseAlt: 10500,
    model: { len: 37.6, rad: 2.0, wingY: -1.1, wingZ: 0.2, span: 34, cr: 6.2, ct: 1.6, sweep: 7.5, dihedral: 5, thick: 0.6, high: false,
      tailZ: 15.5, hspan: 12.4, hcr: 3.6, hct: 1.6, fin: 6.0, fcr: 5.6, fct: 2.4, engine: 'wing', canopy: 'liner',
      colors: ['#f7f8fa', '#2a62c9', '#0f2a5c'], livery: 'tail' },
  },
];
for (const p of PLANES) p.flapMax = p.flaps[p.flaps.length - 1] || 1;

const PlaneModel = (() => {
  function livery(m) {
    const c = document.createElement('canvas'); c.width = 512; c.height = 512; const g = c.getContext('2d');
    const [base, accent, dark] = m.colors, W = 512, H = 512;
    const Y = v => H - v * H; // v: 0 tail → 1 nose
    g.fillStyle = base; g.fillRect(0, 0, W, H);
    g.fillStyle = '#c9cdd3'; g.fillRect(W * 0.38, 0, W * 0.24, H); // belly shade
    if (m.livery === 'stripe') { g.fillStyle = accent; g.fillRect(W * 0.28, 0, W * 0.05, H); g.fillRect(W * 0.67, 0, W * 0.05, H); g.fillStyle = dark; g.fillRect(W * 0.33, 0, W * 0.02, H); g.fillRect(W * 0.65, 0, W * 0.02, H); }
    if (m.livery === 'sunburst') { for (let i = 0; i < 12; i++) { g.fillStyle = i % 2 ? accent : base; g.beginPath(); g.moveTo(W * i / 12, H * 0.55); g.lineTo(W * (i + 1) / 12, H * 0.55); g.lineTo(W * (i + 0.5) / 12, 0); g.fill(); } }
    if (m.livery === 'cheat' || m.livery === 'tail') { g.fillStyle = accent; g.fillRect(W * 0.285, 0, W * 0.03, H); g.fillRect(W * 0.685, 0, W * 0.03, H); g.fillStyle = dark; g.fillRect(W * 0.315, 0, W * 0.012, H); g.fillRect(W * 0.673, 0, W * 0.012, H); }
    if (m.livery === 'tail') { g.fillStyle = accent; g.fillRect(0, Y(0.2), W, H * 0.2); }
    g.fillStyle = '#1a2230';
    if (m.canopy === 'cabin') { g.fillRect(W * 0.12, Y(0.72), W * 0.12, H * 0.14); g.fillRect(W * 0.76, Y(0.72), W * 0.12, H * 0.14); g.fillRect(0, Y(0.78), W * 0.1, H * 0.05); g.fillRect(W * 0.9, Y(0.78), W * 0.1, H * 0.05); }
    if (m.canopy === 'jet' || m.canopy === 'liner') {
      const rows = m.canopy === 'liner' ? 34 : 7, v0 = m.canopy === 'liner' ? 0.22 : 0.45, v1 = m.canopy === 'liner' ? 0.86 : 0.75;
      for (let i = 0; i < rows; i++) { const v = lerp(v0, v1, i / (rows - 1)); for (const u of [0.235, 0.735]) { g.beginPath(); g.ellipse(W * u + W * 0.015, Y(v), W * 0.009, H * (m.canopy === 'liner' ? 0.006 : 0.012), 0, 0, Math.PI * 2); g.fill(); } }
      g.fillRect(W * 0.1, Y(0.955), W * 0.12, H * 0.025); g.fillRect(W * 0.78, Y(0.955), W * 0.12, H * 0.025); g.fillRect(0, Y(0.965), W * 0.08, H * 0.02); g.fillRect(W * 0.92, Y(0.965), W * 0.08, H * 0.02);
      g.fillStyle = '#9aa4b2'; g.fillRect(W * 0.2, Y(0.8), W * 0.02, H * 0.05); g.fillRect(W * 0.78, Y(0.8), W * 0.02, H * 0.05);
    }
    const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4; return t;
  }
  // a lofted surface through cross-sections (each a ring of points), capped at both ends
  function loft(sections) {
    const K = sections[0].length, pos = [], idx = [];
    for (const s of sections) for (const p of s) pos.push(p[0], p[1], p[2]);
    for (let i = 0; i < sections.length - 1; i++) for (let k = 0; k < K; k++) {
      const a = i * K + k, b = i * K + (k + 1) % K, c = a + K, d = b + K;
      idx.push(a, b, d, a, d, c);
    }
    const capS = pos.length / 3; const s0 = sections[0], s1 = sections[sections.length - 1];
    const avg = s => [0, 1, 2].map(i => s.reduce((t, p) => t + p[i], 0) / s.length);
    pos.push(...avg(s0), ...avg(s1));
    for (let k = 0; k < K; k++) { idx.push(capS, (k + 1) % K, k); idx.push(capS + 1, (sections.length - 1) * K + k, (sections.length - 1) * K + (k + 1) % K); }
    const geo = new THREE.BufferGeometry(); geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); geo.setIndex(idx);
    const ng = geo.toNonIndexed(); ng.computeVertexNormals(); return ng;
  }
  // airfoil-ish section between chord fractions f0..f1, at a spanwise station
  function section(le, chord, f0, f1, thick, axis = 'x') {
    const pts = [[f0, 0], [lerp(f0, f1, 0.35), 0.5], [f1, 0.05], [f1, -0.05], [lerp(f0, f1, 0.35), -0.4]];
    const tf = f0 > 0.01 ? 0.45 : 1;
    return pts.map(([f, y]) => axis === 'x' ? [le[0], le[1] + y * thick * tf, le[2] + f * chord] : [le[0] + y * thick * tf, le[1], le[2] + f * chord]);
  }
  // a surface hinged on a line, turning about that line
  function hinged(geo, a, b, mat, side = 1) {
    const axis = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]).normalize();
    const pivot = new THREE.Group(); pivot.position.set(...a);
    const q = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(1, 0, 0), axis);
    pivot.quaternion.copy(q);
    const inv = new THREE.Matrix4().compose(pivot.position, q, new THREE.Vector3(1, 1, 1)).invert();
    geo.applyMatrix4(inv);
    const mesh = new THREE.Mesh(geo, mat); const hold = new THREE.Group(); hold.add(mesh); pivot.add(hold);
    pivot.userData.set = ang => { hold.rotation.x = ang * side; };
    return pivot;
  }
  function wing(m, mat, cs, parts, opt) {
    const { span, cr, ct, sweep, dihedral, thick, y, z, flaps, ail, hinge = 0.72, vertical = false } = opt;
    const half = span / 2, g = new THREE.Group();
    for (const s of [1, -1]) {
      const at = f => { // spanwise station 0..1 → leading edge point and chord
        const d = f * half, dy = Math.tan(dihedral * DEG) * d;
        return vertical ? { le: [0, y + d, z + sweep * f], c: lerp(cr, ct, f) } : { le: [s * d, y + dy, z + sweep * f], c: lerp(cr, ct, f) };
      };
      if (vertical && s < 0) break;
      const ax = vertical ? 'z' : 'x';
      const stations = [0, 0.5, 1];
      g.add(new THREE.Mesh(loft(stations.map(f => { const a = at(f); return section(a.le, a.c, 0, hinge, thick * lerp(1, 0.6, f), ax === 'z' ? 'z' : 'x'); })), mat));
      const surf = (f0, f1, name, sign) => {
        const A = at(f0), B = at(f1);
        const geo = loft([section(A.le, A.c, hinge, 1, thick * lerp(1, 0.6, f0), ax), section(B.le, B.c, hinge, 1, thick * lerp(1, 0.6, f1), ax)]);
        const ha = [A.le[0], A.le[1], A.le[2] + A.c * hinge], hb = [B.le[0], B.le[1], B.le[2] + B.c * hinge];
        const p = hinged(geo, ha, hb, cs, sign); g.add(p); (parts[name] ??= []).push(p);
      };
      if (vertical) { surf(0.05, 0.95, 'rudder', 1); continue; }
      if (flaps) { surf(0.08, flaps, 'flap', s); }
      if (ail) surf(flaps || 0.55, 0.96, s > 0 ? 'ailR' : 'ailL', s);
      if (!flaps && !ail) surf(0.0, 1, 'elev', s);
    }
    return g;
  }
  function build(def, colors) {
    const m = { ...def.model, colors: colors || def.model.colors };
    const root = new THREE.Group(), parts = { gear: [], lights: {} };
    const body = new THREE.MeshPhongMaterial({ map: livery(m), shininess: 60, specular: 0x333333 });
    const paint = new THREE.MeshPhongMaterial({ color: m.colors[0], shininess: 50, specular: 0x222222, side: THREE.DoubleSide });
    const accent = new THREE.MeshPhongMaterial({ color: m.colors[1], shininess: 50, side: THREE.DoubleSide });
    const cs = new THREE.MeshPhongMaterial({ color: new THREE.Color(m.colors[0]).multiplyScalar(0.92), shininess: 40, side: THREE.DoubleSide });
    const dark = new THREE.MeshPhongMaterial({ color: 0x23272e, shininess: 30 });
    const glass = new THREE.MeshPhongMaterial({ color: 0x1b2633, shininess: 120, specular: 0x8899aa, transparent: true, opacity: 0.85 });
    const metal = new THREE.MeshPhongMaterial({ color: 0x9aa3ad, shininess: 80, specular: 0x666666 });
    const L = m.len, R = m.rad;
    // fuselage (lathe around the long axis)
    const prof = [];
    const shape = m.canopy === 'liner' ? [[0, 0.12], [0.06, 0.45], [0.2, 0.92], [0.3, 1], [0.86, 1], [0.94, 0.82], [0.985, 0.5], [1, 0.05]]
      : m.canopy === 'jet' ? [[0, 0.15], [0.12, 0.45], [0.3, 0.9], [0.45, 1], [0.8, 0.95], [0.92, 0.7], [0.985, 0.32], [1, 0.03]]
        : [[0, 0.12], [0.3, 0.38], [0.5, 0.72], [0.65, 1], [0.78, 1], [0.9, 0.85], [0.97, 0.62], [1, 0.3]];
    for (const [t, r] of shape) prof.push(new THREE.Vector2(Math.max(0.02, r * R), (t - 0.5) * L));
    const fus = new THREE.Mesh(new THREE.LatheGeometry(prof, 28).rotateX(-Math.PI / 2), body);
    fus.scale.set(1, m.canopy === 'liner' ? 1.04 : 1.08, 1); root.add(fus);
    if (m.canopy === 'bubble') { const c = new THREE.Mesh(new THREE.SphereGeometry(0.5, 20, 12, 0, Math.PI * 2, 0, Math.PI / 2), glass); c.scale.set(0.9, 0.95, 2.4); c.position.set(0, R * 0.75, 0.15); root.add(c); }
    if (m.canopy === 'cabin') { const c = new THREE.Mesh(new THREE.BoxGeometry(R * 1.7, R * 0.5, L * 0.12), glass); c.position.set(0, R * 1.0, -L * 0.17); c.rotation.x = -0.35; root.add(c); }
    // wings, tail
    root.add(wing(m, paint, cs, parts, { span: m.span, cr: m.cr, ct: m.ct, sweep: m.sweep, dihedral: m.dihedral, thick: m.thick, y: m.wingY, z: m.wingZ - m.cr * 0.3, flaps: 0.5, ail: true }));
    const tailY = m.ttail ? R * 0.6 + m.fin * 0.95 : R * 0.3;
    root.add(wing(m, paint, cs, parts, { span: m.hspan, cr: m.hcr, ct: m.hct, sweep: m.hcr * 0.4, dihedral: m.ttail ? 0 : 3, thick: m.hcr * 0.12, y: tailY, z: m.tailZ - m.hcr * 0.6, hinge: 0.62 }));
    const fin = wing(m, m.livery === 'tail' ? accent : paint, m.livery === 'tail' ? accent : cs, parts, { span: m.fin * 2, cr: m.fcr, ct: m.fct, sweep: m.fcr * 0.6, dihedral: 0, thick: m.fcr * 0.12, y: R * 0.5, z: m.tailZ - m.fcr * 0.75, hinge: 0.65, vertical: true });
    root.add(fin);
    if (m.strut) for (const s of [1, -1]) { const st = new THREE.Mesh(new THREE.CylinderGeometry(0.04, 0.04, 2.9), metal); st.position.set(s * 1.6, -0.05, m.wingZ + 0.2); st.rotation.z = s * 1.05; root.add(st); }
    // engines
    parts.props = [];
    if (m.engine === 'nose') {
      const spinner = new THREE.Mesh(new THREE.ConeGeometry(R * 0.38, R * 0.8, 16).rotateX(-Math.PI / 2), accent);
      spinner.position.set(0, 0, -L / 2 - R * 0.25); root.add(spinner);
      const prop = new THREE.Group(); prop.position.set(0, 0, -L / 2 - R * 0.1);
      for (let i = 0; i < 2; i++) { const bl = new THREE.Mesh(new THREE.BoxGeometry(0.13, 0.95, 0.04).translate(0, 0.5, 0), dark); bl.rotation.z = i * Math.PI; prop.add(bl); }
      const disc = new THREE.Mesh(new THREE.CircleGeometry(0.95, 32), new THREE.MeshBasicMaterial({ color: 0x222222, transparent: true, opacity: 0.18, depthWrite: false, side: THREE.DoubleSide }));
      disc.visible = false; prop.add(disc); prop.userData.disc = disc;
      root.add(prop); parts.props.push(prop);
    } else {
      const spots = m.engine === 'rear' ? [[R * 1.45, R * 0.35, L * 0.22], [-R * 1.45, R * 0.35, L * 0.22]] : [[m.span * 0.17, m.wingY - R * 0.55, m.wingZ - m.cr * 0.55], [-m.span * 0.17, m.wingY - R * 0.55, m.wingZ - m.cr * 0.55]];
      const er = m.engine === 'rear' ? R * 0.42 : R * 0.48, el = m.engine === 'rear' ? R * 2.6 : R * 2.0;
      for (const [x, y, z] of spots) {
        const n = new THREE.Mesh(new THREE.CylinderGeometry(er, er * 0.82, el, 20, 1, true).rotateX(Math.PI / 2), paint); n.position.set(x, y, z); root.add(n);
        const inlet = new THREE.Mesh(new THREE.CircleGeometry(er * 0.95, 20), dark); inlet.position.set(x, y, z - el / 2 + 0.05); inlet.rotation.y = Math.PI; root.add(inlet);
        const fan = new THREE.Mesh(new THREE.CircleGeometry(er * 0.5, 12), metal); fan.position.set(x, y, z - el / 2 + 0.15); fan.rotation.y = Math.PI; root.add(fan);
        const ex = new THREE.Mesh(new THREE.CircleGeometry(er * 0.7, 16), dark); ex.position.set(x, y, z + el / 2 - 0.05); root.add(ex);
        const py = new THREE.Mesh(new THREE.BoxGeometry(m.engine === 'rear' ? R * 0.9 : 0.25, m.engine === 'rear' ? 0.2 : R * 0.6, el * 0.6), paint);
        py.position.set(m.engine === 'rear' ? x * 0.7 : x, m.engine === 'rear' ? y : y + R * 0.45, z); root.add(py);
      }
    }
    // landing gear
    const wheelGeo = new THREE.CylinderGeometry(def.wheelR, def.wheelR, def.wheelR * 0.7, 16).rotateZ(Math.PI / 2);
    const tyre = new THREE.MeshPhongMaterial({ color: 0x1c1c1c, shininess: 10 });
    const legs = [[...def.nose, 0.8], [...def.main, 1], [-def.main[0], def.main[1], def.main[2], 1]];
    for (const [x, y, z, k] of legs) {
      const leg = new THREE.Group(); const topY = m.wingY < 0 && Math.abs(x) > 0.5 ? m.wingY : -R * 0.6;
      leg.position.set(x, topY, z);
      const h = topY - (y + def.wheelR);
      const strut = new THREE.Mesh(new THREE.CylinderGeometry(def.wheelR * 0.18, def.wheelR * 0.18, h), metal); strut.position.y = -h / 2; leg.add(strut);
      const pairs = def.id === 'liner' && Math.abs(x) > 0.5 ? [-0.45, 0.45] : def.id === 'liner' ? [-0.25, 0.25] : [0];
      for (const o of pairs) { const w = new THREE.Mesh(wheelGeo, tyre); w.scale.setScalar(k); w.position.set(o * def.wheelR * 2, -h, 0); leg.add(w); }
      if (!def.gearRetract && def.id !== 'liner') { const fair = new THREE.Mesh(new THREE.SphereGeometry(def.wheelR * 1.15, 10, 8), paint); fair.scale.set(0.55, 0.7, 1.5); fair.position.y = -h; leg.add(fair); }
      root.add(leg); parts.gear.push(leg);
    }
    // lights: nav (red left, green right, white tail), strobes, beacon, landing light
    const glow = (color, size) => { const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: glowTex, color, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, fog: false })); s.scale.setScalar(size); return s; };
    const tipY = m.wingY + Math.tan(m.dihedral * DEG) * m.span / 2;
    const tipZ = m.wingZ - m.cr * 0.3 + m.sweep + m.ct * 0.3;
    parts.lights.red = glow(0xff2020, 1.2 + L * 0.02); parts.lights.red.position.set(-m.span / 2 - 0.1, tipY, tipZ); root.add(parts.lights.red);
    parts.lights.green = glow(0x20ff40, 1.2 + L * 0.02); parts.lights.green.position.set(m.span / 2 + 0.1, tipY, tipZ); root.add(parts.lights.green);
    parts.lights.tail = glow(0xffffff, 1 + L * 0.02); parts.lights.tail.position.set(0, R * 0.3, L / 2); root.add(parts.lights.tail);
    parts.lights.strobes = [glow(0xffffff, 3 + L * 0.05), glow(0xffffff, 3 + L * 0.05)];
    parts.lights.strobes[0].position.copy(parts.lights.red.position); parts.lights.strobes[1].position.copy(parts.lights.green.position);
    root.add(...parts.lights.strobes);
    parts.lights.beacon = glow(0xff3010, 2 + L * 0.04); parts.lights.beacon.position.set(0, R * 1.1, 0); root.add(parts.lights.beacon);
    parts.lights.landing = glow(0xfff4d0, 4 + L * 0.08); parts.lights.landing.position.set(0, -R * 0.4, -L / 2 + R); root.add(parts.lights.landing);
    root.traverse(o => { if (o.isMesh) o.castShadow = false; });
    return { root, parts };
  }
  const glowTex = (() => {
    const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d'), gr = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    gr.addColorStop(0, 'rgba(255,255,255,1)'); gr.addColorStop(0.2, 'rgba(255,255,255,.8)'); gr.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = gr; g.fillRect(0, 0, 64, 64); return new THREE.CanvasTexture(c);
  })();
  return { build, glowTex };
})();
