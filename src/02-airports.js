// ===== Airports (OurAirports, public domain) =====
const Airports = (() => {
  const list = [], cells = new Map(), byIdent = new Map();
  const M_PER_DEG = Math.PI * R_EARTH / 180;
  const raw = $('airportData').textContent.trim().split('\n');
  for (const line of raw) {
    const f = line.split(';');
    if (f.length < 9) continue;
    const ap = { ident: f[0], name: f[1], city: f[2], cc: f[3], lat: +f[4], lon: +f[5], elev: (f[6] === '' ? 0 : +f[6]) / FT, large: f[7] === 'L', runways: [] };
    for (const r of f[8].split('|')) {
      const g = r.split(',');
      if (g.length < 10) continue;
      const lat1 = +g[2], lon1 = +g[3], lat2 = lat1 + g[4] / 1e5, lon2 = lon1 + g[5] / 1e5;
      const e1 = g[7] === '' ? ap.elev : g[7] / FT, e2 = g[8] === '' ? (g[7] === '' ? ap.elev : e1) : g[8] / FT;
      const rw = {
        ap, id1: g[0], id2: g[1], lat1, lon1, lat2, lon2, width: Math.max(18, (+g[6] || 100) / FT), e1, e2, surface: g[9],
        len: Geo.dist(lat1, lon1, lat2, lon2), hdg1: Geo.bearing(lat1, lon1, lat2, lon2),
        clat: (lat1 + lat2) / 2, clon: (lon1 + lon2) / 2,
      };
      rw.hdg2 = wrap360(rw.hdg1 + 180);
      rw.elev = (e1 + e2) / 2;
      rw.cosLat = Math.cos(rw.clat * DEG);
      rw.sinH = Math.sin(rw.hdg1 * DEG); rw.cosH = Math.cos(rw.hdg1 * DEG);
      if (rw.len > 300) ap.runways.push(rw);
    }
    if (!ap.runways.length) continue;
    ap.elev = ap.runways[0].elev;
    ap.reach = Math.max(...ap.runways.map(r => Geo.dist(ap.lat, ap.lon, r.clat, r.clon) + r.len / 2));
    list.push(ap); byIdent.set(ap.ident, ap);
    const key = Math.floor(ap.lat) + ',' + Math.floor(ap.lon);
    if (!cells.has(key)) cells.set(key, []);
    cells.get(key).push(ap);
  }
  // runway-local coordinates: along (m, from the centre toward end 2) and cross (m, right of the end-1 direction)
  function local(rw, lat, lon) {
    const dx = (lon - rw.clon) * M_PER_DEG * rw.cosLat, dy = (lat - rw.clat) * M_PER_DEG;
    return { along: dx * rw.sinH + dy * rw.cosH, cross: dx * rw.cosH - dy * rw.sinH };
  }
  function elevAt(rw, along) { return lerp(rw.e1, rw.e2, clamp(along / rw.len + 0.5, 0, 1)); }
  function pointAt(rw, along, cross = 0) {
    const dy = along * rw.cosH - cross * rw.sinH, dx = along * rw.sinH + cross * rw.cosH;
    return { lat: rw.clat + dy / M_PER_DEG, lon: rw.clon + dx / (M_PER_DEG * rw.cosLat) };
  }
  function near(lat, lon, radius) {
    const out = [], dLat = Math.ceil(radius / M_PER_DEG), dLon = Math.ceil(radius / (M_PER_DEG * Math.max(0.05, Math.cos(lat * DEG))));
    const la0 = Math.floor(lat), lo0 = Math.floor(lon);
    for (let a = la0 - dLat; a <= la0 + dLat; a++)
      for (let o = lo0 - Math.min(dLon, 180); o <= lo0 + Math.min(dLon, 180); o++) {
        const c = cells.get(a + ',' + (((o + 180) % 360 + 360) % 360 - 180));
        if (c) for (const ap of c) if (Geo.dist(lat, lon, ap.lat, ap.lon) < radius) out.push(ap);
      }
    return out;
  }
  // the runways of every airport that has one within `radius`: at wide airports they end far from the airport's own point
  function runwaysNear(lat, lon, radius) { const r = []; for (const ap of near(lat, lon, radius + 9000)) if (Geo.dist(lat, lon, ap.lat, ap.lon) < radius + ap.reach) r.push(...ap.runways); return r; }
  function nearest(lat, lon, maxDist = 3e6) {
    let best = null, bd = maxDist;
    for (let r = 50000; r <= maxDist * 2; r *= 2) {
      for (const ap of near(lat, lon, Math.min(r, maxDist))) { const d = Geo.dist(lat, lon, ap.lat, ap.lon); if (d < bd) { bd = d; best = ap; } }
      if (best || r >= maxDist) break;
    }
    return best;
  }
  const fold = s => s.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
  for (const ap of list) ap.key = fold(`${ap.ident} ${ap.name} ${ap.city} ${ap.cc}`);
  function search(q, limit = 30) {
    q = fold(q.trim());
    if (!q) return [];
    const words = q.split(/\s+/), hits = [];
    for (const ap of list) {
      if (!words.every(w => ap.key.includes(w))) continue;
      let score = ap.large ? 2 : 0;
      if (ap.ident.toLowerCase() === q) score += 100;
      else if (ap.ident.toLowerCase().startsWith(q)) score += 20;
      if (fold(ap.city).startsWith(words[0])) score += 6;
      hits.push([score, ap]);
    }
    hits.sort((a, b) => b[0] - a[0]);
    return hits.slice(0, limit).map(h => h[1]);
  }
  // every direction you can land or take off: [runway, true heading, end used as threshold]
  function ends(ap) {
    const out = [];
    for (const rw of ap.runways) { out.push({ rw, id: rw.id1, hdg: rw.hdg1, dir: 1 }); out.push({ rw, id: rw.id2, hdg: rw.hdg2, dir: -1 }); }
    return out;
  }
  // threshold point and the landing direction for one end
  function threshold(end, inset = 0) {
    const along = end.dir * (-end.rw.len / 2 + inset);
    return { ...pointAt(end.rw, along), elev: elevAt(end.rw, along), along };
  }
  const FEATURED = ['KSFO', 'KJFK', 'EGLL', 'LFPG', 'EDDF', 'LOWI', 'LSZH', 'LIRF', 'LTFM', 'OMDB', 'VIDP', 'VQPR', 'WSSS', 'VHHH', 'RJTT', 'YSSY', 'NZQN', 'PHNL', 'TNCM', 'LPMA', 'KLAS', 'KASE', 'CYVR', 'SBGL', 'SCEL', 'FACT', 'HECA', 'BIKF', 'ENSB'].filter(id => byIdent.has(id));
  return { list, byIdent, local, elevAt, pointAt, near, runwaysNear, nearest, search, ends, threshold, FEATURED, M_PER_DEG };
})();
