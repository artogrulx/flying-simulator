//! Real buildings, roads and woods from OpenStreetMap (OpenFreeMap's free vector tiles, OpenMapTiles layout, no key).
//! A small reader for Mapbox Vector Tiles, and the makers that turn a tile into houses, towers and strips of road.
use crate::draw2d::Contour;
use crate::geo::*;
use crate::terrain::Key;
use crate::texgen::*;
use crate::things::{mat, Mat, SMesh};
use glam::{Vec2, Vec3};
use std::io::Read;

pub const INFO: &str = "https://tiles.openfreemap.org/planet";
const HOST: &str = "https://tiles.openfreemap.org/";

/// a cursor over protobuf bytes; every read checks the end, so broken files end in None
struct Rd<'a> { b: &'a [u8], p: usize }
impl<'a> Rd<'a> {
    fn varint(&mut self) -> Option<u64> { let (mut r, mut s) = (0u64, 0); loop { let b = *self.b.get(self.p)?; self.p += 1; r |= ((b & 0x7f) as u64) << s; if b & 0x80 == 0 { return Some(r); } s += 7; if s > 63 { return None; } } }
    fn bytes(&mut self) -> Option<&'a [u8]> { let l = self.varint()? as usize; let e = self.p.checked_add(l)?; let r = self.b.get(self.p..e)?; self.p = e; Some(r) }
    /// the next field: its number and its contents (numbers in .0, bytes in .1)
    fn field(&mut self) -> Option<(u64, u64, &'a [u8])> {
        if self.p >= self.b.len() { return None; }
        let k = self.varint()?;
        match k & 7 { 0 => Some((k >> 3, self.varint()?, &[])), 2 => Some((k >> 3, 0, self.bytes()?)), t @ (1 | 5) => { let n = if t == 1 { 8 } else { 4 }; let r = self.b.get(self.p..self.p + n)?; self.p += n; let mut v = [0u8; 8]; v[..n].copy_from_slice(r); let bits = u64::from_le_bytes(v); Some((k >> 3, if n == 4 { (f32::from_bits(bits as u32) as f64).to_bits() } else { bits }, &[])) } _ => None }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Val { Str(String), Num(f64) }
impl Val { pub fn num(&self) -> f64 { match self { Val::Num(n) => *n, Val::Str(s) => s.parse().unwrap_or(0.0) } } pub fn str(&self) -> &str { match self { Val::Str(s) => s, _ => "" } } }
pub struct Feature { pub kind: u8, pub tags: Vec<(String, Val)>, pub geom: Vec<Contour> } // kind 1 points, 2 lines, 3 areas; 0..1 across the tile
impl Feature { pub fn tag(&self, k: &str) -> Option<&Val> { self.tags.iter().find(|t| t.0 == k).map(|t| &t.1) } pub fn class(&self) -> &str { self.tag("class").map(|v| v.str()).unwrap_or("") } }

pub fn decode(b: &[u8], want: &[&str]) -> Vec<(String, Vec<Feature>)> {
    let mut out = vec![]; let mut r = Rd { b, p: 0 };
    while let Some((f, _, lb)) = r.field() {
        if f != 3 { continue; }
        let (mut name, mut keys, mut vals, mut feats, mut ext) = (String::new(), vec![], vec![], vec![], 4096.0f32);
        let mut l = Rd { b: lb, p: 0 };
        while let Some((f, n, d)) = l.field() { match f { 1 => name = String::from_utf8_lossy(d).into(), 2 => feats.push(d), 3 => keys.push(String::from_utf8_lossy(d).to_string()), 4 => vals.push(value(d)), 5 => ext = (n as f32).max(1.0), _ => {} } }
        if !want.contains(&name.as_str()) { continue; }
        out.push((name, feats.into_iter().filter_map(|d| feature(d, &keys, &vals, ext)).collect()));
    }
    out
}
fn value(b: &[u8]) -> Val { let mut r = Rd { b, p: 0 }; match r.field() { Some((1, _, d)) => Val::Str(String::from_utf8_lossy(d).into()), Some((2 | 3, n, _)) => Val::Num(f64::from_bits(n)), Some((6, n, _)) => Val::Num(((n >> 1) as i64 ^ -((n & 1) as i64)) as f64), Some((_, n, _)) => Val::Num(n as f64), None => Val::Num(0.0) } }
fn feature(b: &[u8], keys: &[String], vals: &[Val], ext: f32) -> Option<Feature> {
    let mut r = Rd { b, p: 0 }; let (mut kind, mut tags, mut geom) = (0u8, vec![], vec![]);
    while let Some((f, n, d)) = r.field() { match f {
        2 => { let mut t = Rd { b: d, p: 0 }; while t.p < d.len() { let (k, v) = (t.varint()? as usize, t.varint()? as usize); tags.push((keys.get(k)?.clone(), vals.get(v)?.clone())); } }
        3 => kind = n as u8,
        4 => { let mut g = Rd { b: d, p: 0 }; let (mut x, mut y) = (0i64, 0i64); let mut cur: Contour = vec![]; let zz = |n: u64| (n >> 1) as i64 ^ -((n & 1) as i64);
            while g.p < d.len() { let c = g.varint()?; let (id, n) = (c & 7, c >> 3); if n > 1 << 20 { return None; } if id == 7 { continue; }
                for _ in 0..n { x += zz(g.varint()?); y += zz(g.varint()?); if id == 1 && !cur.is_empty() { geom.push(std::mem::take(&mut cur)); } cur.push([x as f32 / ext, y as f32 / ext]); } }
            if !cur.is_empty() { geom.push(cur); } }
        _ => {}
    } }
    Some(Feature { kind, tags, geom })
}
fn area2(c: &Contour) -> f32 { let n = c.len(); (0..n).map(|i| { let (a, b) = (c[i], c[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum() }
/// rings to shapes: an outline, and the holes that follow it
fn shapes(f: &Feature) -> Vec<Vec<Contour>> { let mut out: Vec<Vec<Contour>> = vec![]; for g in &f.geom { if g.len() < 3 { continue; } let mut g = g.clone(); if g.first() == g.last() { g.pop(); } if g.len() < 3 { continue; } if area2(&g) > 0.0 || out.is_empty() { out.push(vec![g]); } else { out.last_mut().unwrap().push(g); } } out }

#[derive(Default)]
pub struct Tile { pub buildings: Vec<(Vec<Contour>, f32, f32)>, pub roads: Vec<(Contour, f32)>, pub woods: Vec<Vec<Contour>>, pub aprons: Vec<Vec<Contour>>, pub taxi: Vec<Contour> }
pub fn prepare(b: &[u8]) -> Tile {
    let mut t = Tile::default();
    for (name, feats) in decode(b, &["building", "transportation", "landcover", "aeroway"]) { for f in &feats { match (name.as_str(), f.kind) {
        ("building", 3) => { if f.tag("hide_3d").is_some_and(|v| *v != Val::Num(0.0)) { continue; } let h = f.tag("render_height").map(|v| v.num()).filter(|h| *h > 0.0).unwrap_or(6.0) as f32; let mh = f.tag("render_min_height").map(|v| v.num()).unwrap_or(0.0) as f32; for s in shapes(f) { t.buildings.push((s, h, mh)); } }
        ("transportation", 2) => { if f.tag("brunnel").is_some_and(|v| v.str() == "tunnel") { continue; } let w = match f.class() { "motorway" => 20.0, "trunk" => 16.0, "primary" => 11.0, "secondary" => 9.5, "tertiary" => 8.0, "minor" => 6.0, _ => continue }; for g in &f.geom { if g.len() > 1 { t.roads.push((g.clone(), w)); } } }
        ("landcover", 3) if f.class() == "wood" => t.woods.extend(shapes(f)),
        ("aeroway", 3) if matches!(f.class(), "apron" | "taxiway") => t.aprons.extend(shapes(f)),
        ("aeroway", 2) if f.class() == "taxiway" => t.taxi.extend(f.geom.iter().filter(|g| g.len() > 1).cloned()),
        _ => {}
    } } }
    t
}

/// fetch a tile: from the disk, or from the free server (whose address changes with every new map, so it is asked for first)
pub fn fetch(agent: &ureq::Agent, k: Key) -> Option<Vec<u8>> {
    let path = crate::terrain::cache_dir().join("osm").join(format!("{}_{}_{}.pbf", k.z, k.x, k.y));
    if let Ok(b) = std::fs::read(&path) { return Some(b); }
    let url = if let Ok(b) = std::env::var("FLYSIM_TILES") { format!("{b}/osm/{}/{}/{}.pbf", k.z, k.x, k.y) } else {
        static URL: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        let mut u = URL.lock().unwrap();
        if u.is_none() { let j: serde_json::Value = agent.get(INFO).call().ok()?.into_json().ok()?; let t = j.get("tiles")?.get(0)?.as_str()?; if !t.starts_with(HOST) { return None; } *u = Some(t.to_string()); }
        u.as_ref()?.replace("{z}", &k.z.to_string()).replace("{x}", &k.x.to_string()).replace("{y}", &k.y.to_string())
    };
    let mut buf = Vec::new();
    match agent.get(&url).call() {
        Ok(r) => { r.into_reader().take(12 << 20).read_to_end(&mut buf).ok()?; }
        Err(ureq::Error::Status(404 | 400, _)) => {} // nothing mapped here
        Err(_) => return None,
    }
    if let Some(p) = path.parent() { let _ = std::fs::create_dir_all(p); }
    let _ = std::fs::write(&path, &buf);
    Some(buf)
}

// ---- shapes ----
/// a ring cut to the tile's square
pub fn clip(c: &Contour) -> Contour {
    let mut p = c.clone();
    if p.iter().all(|q| (0.0..=1.0).contains(&q[0]) && (0.0..=1.0).contains(&q[1])) { return p; }
    for (ax, lim, below) in [(0, 0.0f32, false), (0, 1.0, true), (1, 0.0, false), (1, 1.0, true)] {
        let n = p.len(); let mut out = vec![];
        for i in 0..n { let (c, q) = (p[i], p[(i + n - 1) % n]); let inn = |v: f32| if below { v <= lim } else { v >= lim };
            if inn(c[ax]) != inn(q[ax]) { let k = (lim - q[ax]) / (c[ax] - q[ax]); let mut r = [q[0] + (c[0] - q[0]) * k, q[1] + (c[1] - q[1]) * k]; r[ax] = lim; out.push(r); }
            if inn(c[ax]) { out.push(c); } }
        p = out; if p.is_empty() { break; }
    }
    p
}
pub fn inside(s: &[Contour], x: f32, y: f32) -> bool { let mut w = false; for c in s { let n = c.len(); for i in 0..n { let (a, b) = (c[i], c[(i + 1) % n]); if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] { w = !w; } } } w }
/// a flat shape to triangles (ear clipping; holes are joined to the outline first)
pub fn triangulate(s: &[Vec<Vec2>]) -> Vec<[Vec2; 3]> {
    let area = |p: &[Vec2]| (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>();
    let mut p = s[0].clone(); if area(&p) < 0.0 { p.reverse(); }
    let mut holes: Vec<Vec<Vec2>> = s[1..].iter().filter(|h| h.len() > 2).map(|h| { let mut h = h.clone(); if area(&h) > 0.0 { h.reverse(); } h }).collect();
    holes.sort_by(|a, b| { let m = |h: &Vec<Vec2>| h.iter().map(|q| q.x).fold(f32::MIN, f32::max); m(b).total_cmp(&m(a)) });
    for h in holes { // a bridge from the hole's rightmost corner to the nearest corner it can see
        let k = (0..h.len()).max_by(|a, b| h[*a].x.total_cmp(&h[*b].x)).unwrap(); let q = h[k];
        let cross = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| { let o = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a); o(a, b, c) * o(a, b, d) < 0.0 && o(c, d, a) * o(c, d, b) < 0.0 };
        let n = p.len(); let Some(j) = (0..n).filter(|&j| (0..n).all(|i| !cross(q, p[j], p[i], p[(i + 1) % n]))).min_by(|a, b| (p[*a] - q).length().total_cmp(&(p[*b] - q).length())) else { continue };
        let mut r = p[..=j].to_vec(); r.extend(h[k..].iter().chain(&h[..=k])); r.extend_from_slice(&p[j..]); p = r;
    }
    let mut out = vec![]; let mut guard = 0;
    while p.len() > 3 && guard < 4000 {
        let n = p.len(); let mut cut = None;
        for i in 0..n { let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]); let ar = (b - a).perp_dot(c - a); if ar <= 1e-7 { if ar.abs() <= 1e-7 { cut = Some((i, false)); break; } continue; }
            let hit = p.iter().any(|q| *q != a && *q != b && *q != c && (b - a).perp_dot(*q - a) >= 0.0 && (c - b).perp_dot(*q - b) >= 0.0 && (a - c).perp_dot(*q - c) >= 0.0);
            if !hit { cut = Some((i, true)); break; } }
        let Some((i, real)) = cut else { break }; if real { out.push([p[(i + n - 1) % n], p[i], p[(i + 1) % n]]); } p.remove(i); guard += 1;
    }
    if p.len() == 3 { out.push([p[0], p[1], p[2]]); }
    out
}
/// the smallest rectangle round a shape: middle, direction of the long side, half length, half width
fn rect_of(p: &[Vec2]) -> Option<(Vec2, Vec2, f32, f32)> {
    let n = p.len(); let mut best: Option<(f32, Vec2, Vec2, f32, f32)> = None;
    for i in 0..n { let e = p[(i + 1) % n] - p[i]; if e.length() < 0.5 { continue; } let a = e.normalize(); let b = a.perp(); let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)); for q in p { let v = Vec2::new(q.dot(a), q.dot(b)); lo = lo.min(v); hi = hi.max(v); } let s = hi - lo; let c = (lo + hi) / 2.0; if best.as_ref().is_none_or(|b| s.x * s.y < b.0) { best = Some((s.x * s.y, a * c.x + b * c.y, a, s.x / 2.0, s.y / 2.0)); } }
    best.map(|(_, c, a, l, w)| if l >= w { (c, a, l, w) } else { (c, a.perp(), w, l) })
}

const fn h3(c: u32) -> [f32; 3] { [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0] }
const PAL: [&[u32]; 4] = [&[0xf2ede2, 0xe9e1cf, 0xf1e6c8, 0xe6e8e3, 0xdcd3c3, 0xefe2d2, 0xd8cfc0, 0xe8d8bd], &[0xe4ddd0, 0xd6cfc4, 0xcdbfae, 0xb9a48e, 0x9e6f58, 0xd9d4cc, 0xc4c0b8, 0xa8826a], &[0xc9ccd0, 0xb8bec6, 0xd5d6d6, 0xa9b2bc, 0xe0dfda, 0x9aa4ae], &[0xd9dadb, 0xc9cbcc, 0xb4b9bd, 0xe3e1dc, 0x9ea6ad, 0xc7c2b5]];
const ROOFS: [u32; 3] = [0xc06a4c, 0xcf7a52, 0xa95a42];
const SLATES: [u32; 3] = [0x8a8d92, 0x9b9693, 0xab8a7a];

/// from tile coordinates to metres round the middle of the tile (on the round earth)
pub struct Place { pub frame: Frame, lon0: f64, lon1: f64, y: u32, z: u8 }
impl Place {
    pub fn new(k: Key) -> Place { let b = k.bounds(); let lat = tile_lat(k.y as f64 + 0.5, k.z); Place { frame: Frame::new(lat, (b.2 + b.3) / 2.0), lon0: b.2, lon1: b.3, y: k.y, z: k.z } }
    pub fn geo(&self, u: f32, v: f32) -> (f64, f64) { (tile_lat(self.y as f64 + v as f64, self.z), lerp(self.lon0, self.lon1, u as f64)) }
    pub fn at(&self, u: f32, v: f32, h: f64) -> Vec3 { let (la, lo) = self.geo(u, v); self.frame.from_geo(la, lo, h).as_vec3() }
}

/// walls, roofs and roads of a tile. `height` gives the ground, `photo` the colour seen from above (0..1)
pub fn build(k: Key, t: &Tile, height: &dyn Fn(f64, f64) -> f64, photo: &dyn Fn(f32, f32) -> [f32; 3], clear: &dyn Fn(f64, f64) -> bool, clear_taxi: &dyn Fn(f64, f64) -> bool, most: usize) -> (SMesh, SMesh) {
    // (walls, roads)
    let pl = Place::new(k); let mut m = SMesh::default();
    for (bi, (rings, h, mh)) in t.buildings.iter().enumerate() {
        if m.v.len() > most { break; }
        let rs: Vec<Contour> = rings.iter().map(clip).filter(|r| r.len() > 2).collect();
        if rs.is_empty() || rs[0].len() > 400 { continue; }
        let whole = rs[0].len() == rings[0].len() && rings.len() == 1;
        let (mut gmin, mut gmax) = (f64::MAX, f64::MIN); let (mut cu, mut cv) = (0.0, 0.0); let n0 = rs[0].len() as f32;
        for p in &rs[0] { let (la, lo) = pl.geo(p[0], p[1]); let g = height(la, lo); gmin = gmin.min(g); gmax = gmax.max(g); cu += p[0] / n0; cv += p[1] / n0; }
        { let (la, lo) = pl.geo(cu, cv); if !clear(la, lo) { continue; } }
        let loc: Vec<Vec<Vec2>> = rs.iter().map(|r| r.iter().map(|p| { let q = pl.at(p[0], p[1], 0.0); Vec2::new(q.x, q.z) }).collect()).collect();
        let base = pl.at(cu, cv, 0.0).y;
        let p0 = &loc[0]; let n = p0.len(); let area = (0..n).map(|i| p0[i].perp_dot(p0[(i + 1) % n])).sum::<f32>().abs() / 2.0;
        if area < 9.0 { continue; }
        let h = h.max(2.5); let lifted = *mh > 0.0;
        // what kind of building: 0 house, 1 flats, 2 offices and towers, 3 sheds and factories
        let kind = if h > 40.0 || (h > 24.0 && area > 1200.0) { 2 } else if area > 2500.0 && h <= 16.0 { 3 } else if area < 260.0 && h <= 13.0 { 0 } else { 1 };
        let sd = hash2((k.x as i32).wrapping_mul(977).wrapping_add(bi as i32), (k.y as i32).wrapping_mul(131).wrapping_sub(bi as i32)) as f32;
        let col = h3(PAL[kind][(sd * PAL[kind].len() as f32) as usize % PAL[kind].len()]); let ph = photo(cu, cv);
        // the texture of the walls: one picture is 4 storeys and 4 windows high and wide (8 by 8 for offices)
        let wall = match kind { 0 => mat(col, HOUSE, 1.0).size(13.0, 12.0).glow(1.0), 1 => if sd * 7.0 % 1.0 < 0.3 { mat([0.95, 0.93, 0.9], BRICK, 1.0).size(3.6, 2.6) } else { mat(col, HOUSE, 1.0).size(13.6, 12.4).glow(1.0) }, 2 => if sd * 5.0 % 1.0 < 0.5 { mat([col[0] * 1.05, col[1] * 1.05, col[2] * 1.05], FACADE, 1.0).size(18.0, 15.0).glow(0.9) } else { mat(col, OFFICE, 1.0).size(26.0, 28.0).glow(1.0) }, _ => mat(col, METAL, 7.0) };
        let (g0, g1) = (gmin as f32 + base, gmax as f32 + base);
        let cen = p0.iter().copied().sum::<Vec2>() / n as f32;
        if kind == 0 && !lifted && whole && n <= 8 && let Some((c, a, l, w)) = rect_of(p0) && area / (4.0 * l * w) > 0.8 && w > 1.5 {
            // a house: a pitched roof over its rectangle, hipped or gabled, in tiles or slates
            let roof_h = (w * 2.0 * 0.42).clamp(1.6, 4.5); let wall_h = (h - roof_h * 0.6).max(2.8); let top = (g0 + wall_h).max(g1 + 1.2); let b = a.perp();
            let cs = [c - a * l - b * w, c + a * l - b * w, c + a * l + b * w, c - a * l + b * w];
            walls(&mut m, &cs, None, g0 - 3.0, top, g0, &wall, c, sd);
            let set = if ph[0] > ph[1] * 1.06 { ROOFS } else { SLATES }; let r = h3(set[(sd * 7.3 % 1.0 * 3.0) as usize % 3]); let roof = mat([r[0], r[1], r[2]], TILES, 1.0).size(5.0, 4.5);
            let hip = sd * 13.1 % 1.0 < 0.5; let ins = if hip { w } else { 0.0 }; let o = 0.45f32; let v = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
            let (r0, r1) = (v(c - a * (l - ins + if hip { 0.0 } else { o }), top + roof_h), v(c + a * (l - ins + if hip { 0.0 } else { o }), top + roof_h));
            let e = |sa: f32, sb: f32| v(c + a * sa * (l + o) + b * sb * (w + o), top - 0.22);
            let up = Vec3::new(0.0, 1.0, 0.0); let face = |m: &mut SMesh, p: &[Vec3], mm: &Mat| roof_face(m, p, mm, up);
            face(&mut m, &[e(-1.0, -1.0), e(1.0, -1.0), r1, r0], &roof); face(&mut m, &[e(1.0, 1.0), e(-1.0, 1.0), r0, r1], &roof);
            if hip { face(&mut m, &[e(1.0, -1.0), e(1.0, 1.0), r1], &roof); face(&mut m, &[e(-1.0, 1.0), e(-1.0, -1.0), r0], &roof); }
            else { let g = mat(col, FABRIC, 3.0); for s in [1.0f32, -1.0] { let (p, q, t) = (v(c + a * s * l - b * w, top), v(c + a * s * l + b * w, top), v(c + a * s * l, top + roof_h)); let out = Vec3::new(a.x * s, 0.0, a.y * s); let t3 = if (q - p).cross(t - p).dot(out) > 0.0 { [p, q, t] } else { [q, p, t] }; m.tri(t3, [Vec2::ZERO, Vec2::new(2.0, 0.0), Vec2::new(1.0, 1.0)], &g); } }
            if sd * 29.0 % 1.0 < 0.6 { let q = c + a * l * 0.45 + b * w * 0.35; m.boxy(Vec3::new(q.x, top + roof_h * 0.35, q.y), Vec2::new(0.35, 0.35), roof_h * 0.65 + 0.9, &mat([0.8, 0.66, 0.6], BRICK, 1.2), &mat([0.3; 3], CONCRETE, 3.0)); }
            continue;
        }
        let (bottom, top) = if lifted { (g0 + mh, g0 + h) } else { (g0 - 3.0, (g0 + h).max(g1 + 1.5)) };
        if top - bottom < 1.0 { continue; }
        for (ri, r) in loc.iter().enumerate() { walls(&mut m, r, Some(&rs[ri]), bottom, top, g0, &wall, if ri == 0 { cen } else { Vec2::splat(f32::NAN) }, sd); }
        // a flat roof in the colour seen on the photo, and the machines on it
        let rc = [(ph[0] * 1.5 + 0.12).min(0.95), (ph[1] * 1.5 + 0.12).min(0.95), (ph[2] * 1.5 + 0.12).min(0.95)]; let roof = mat(rc, if kind == 3 { METAL } else { CONCRETE }, if kind == 3 { 9.0 } else { 14.0 });
        for t in triangulate(&loc) { let mut q = t.map(|p| Vec3::new(p.x, top, p.y)); if (q[1] - q[0]).cross(q[2] - q[0]).y < 0.0 { q.swap(1, 2); } m.tri(q, q.map(|p| Vec2::new(p.x, p.z) / roof.m), &roof); }
        if area > 300.0 && kind > 0 { for i in 0..((area / 500.0) as i32).clamp(1, 5) { let f = hash2(bi as i32 * 7 + i, k.x as i32) as f32; let j = (f * n as f32) as usize % n; let q = cen + (p0[j] - cen) * (0.25 + 0.3 * hash2(i, bi as i32) as f32); if !inside(&[p0.iter().map(|p| [p.x, p.y]).collect()], q.x, q.y) { continue; } let s = 1.4 + 2.2 * f; m.boxy(Vec3::new(q.x, top, q.y), Vec2::new(s, s * 0.7), 1.3 + 1.6 * f, &mat([0.72, 0.74, 0.77], METAL, 3.0), &mat([0.6; 3], CONCRETE, 6.0)); } }
        if h > 90.0 { m.rod(Vec3::new(cen.x, top, cen.y), Vec3::new(cen.x, top + h * 0.12, cen.y), 0.35, &mat([0.8; 3], METAL, 2.0)); m.boxy(Vec3::new(cen.x, top + h * 0.12, cen.y), Vec2::splat(0.5), 0.9, &mat([1.0, 0.12, 0.08], FLAT, 1.0).glow(3.0), &mat([1.0, 0.1, 0.1], FLAT, 1.0).glow(3.0)); }
    }
    let mut r = SMesh::default();
    for (line, w) in &t.roads { ribbon(&mut r, &pl, line, *w, height, clear, &mat([0.9; 3], ROAD, 1.0), if *w < 7.0 { 0.16 } else { 0.22 }); }
    let plain = mat([0.62, 0.62, 0.64], CONCRETE, 30.0);
    for a in &t.aprons { let rs: Vec<Contour> = a.iter().map(clip).filter(|r| r.len() > 2).collect(); if rs.is_empty() || rs[0].len() > 300 { continue; }
        let loc: Vec<Vec<Vec2>> = rs.iter().map(|r| r.iter().map(|p| Vec2::new(p[0], p[1])).collect()).collect();
        for t in triangulate(&loc) { let mut q = t.map(|p| { let (la, lo) = pl.geo(p.x, p.y); pl.at(p.x, p.y, height(la, lo) + 0.06) }); if (q[1] - q[0]).cross(q[2] - q[0]).y < 0.0 { q.swap(1, 2); } let mut mm = plain; mm.layer += 300.0; m_flat(&mut r, q, &mm); } }
    for l in &t.taxi { ribbon(&mut r, &pl, l, 18.0, height, clear_taxi, &mat([1.0; 3], TAXI, 1.0), 0.1); }
    (m, r)
}
fn m_flat(m: &mut SMesh, q: [Vec3; 3], mm: &Mat) { let b = m.v.len() as u32; for p in q { m.vert(p, Vec3::Y, Vec2::new(p.x, p.z) / mm.m, mm, 1.0); } m.i.extend_from_slice(&[b, b + 1, b + 2]); }
fn roof_face(m: &mut SMesh, p: &[Vec3], mm: &Mat, up: Vec3) {
    let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(up); if n.y < 0.0 { n = -n; }
    let along = (p[1] - p[0]).normalize_or(Vec3::X); let rise = n.cross(along); let b = m.v.len() as u32;
    for q in p { let d = *q - p[0]; let v = d.dot(rise); m.vert(*q, n, Vec2::new(d.dot(along) / mm.m.x, if rise.y > 0.0 { -v } else { v } / mm.m.y), mm, 1.0); }
    let flip = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0;
    for i in 1..p.len() as u32 - 1 { m.i.extend_from_slice(&if flip { [b, b + i + 1, b + i] } else { [b, b + i, b + i + 1] }); }
}
/// walls along a ring, the windows counted from the ground; none along a cut at the edge of the tile
#[allow(clippy::too_many_arguments)]
fn walls(m: &mut SMesh, p: &[Vec2], uv: Option<&Contour>, bottom: f32, top: f32, g0: f32, w: &Mat, _c: Vec2, sd: f32) {
    let n = p.len(); let ccw = (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum::<f32>() > 0.0; let outer = !_c.is_nan(); let mut u = (sd * 40.0).floor() * 0.25;
    for i in 0..n { let (a, b) = (p[i], p[(i + 1) % n]); let len = (b - a).length();
        if let Some(r) = uv { let (q, s) = (r[i], r[(i + 1) % n]); if (q[0] == s[0] && (q[0] <= 0.0 || q[0] >= 1.0)) || (q[1] == s[1] && (q[1] <= 0.0 || q[1] >= 1.0)) { continue; } }
        // whole windows on every wall: the picture is stretched a little to fit
        let wins = if w.glow > 0.0 { (len / w.m.x * 4.0).round().max(if len < 2.0 { 0.0 } else { 1.0 }) / 4.0 } else { len / w.m.x };
        let (u0, u1) = (u, u + wins); u = u1 + 0.25 * ((i % 3) as f32);
        let nrm = { let d = (b - a).normalize_or(Vec2::X); let o = if ccw == outer { Vec2::new(d.y, -d.x) } else { Vec2::new(-d.y, d.x) }; Vec3::new(o.x, 0.0, o.y) };
        let (v0, v1) = (-(bottom - g0) / w.m.y, -(top - g0) / w.m.y); let bi = m.v.len() as u32;
        for (q, uu) in [(a, u0), (b, u1)] { m.vert(Vec3::new(q.x, bottom, q.y), nrm, Vec2::new(uu, v0), w, 0.72); m.vert(Vec3::new(q.x, top, q.y), nrm, Vec2::new(uu, v1), w, 1.0); }
        m.i.extend_from_slice(&if ccw == outer { [bi, bi + 1, bi + 3, bi, bi + 3, bi + 2] } else { [bi, bi + 3, bi + 1, bi, bi + 2, bi + 3] });
    }
}
#[allow(clippy::too_many_arguments)]
fn ribbon(m: &mut SMesh, pl: &Place, line: &Contour, w: f32, height: &dyn Fn(f64, f64) -> f64, clear: &dyn Fn(f64, f64) -> bool, mm: &Mat, lift: f64) {
    // points every 25 m or so, draped on the ground
    let size = (pl.at(1.0, 0.5, 0.0) - pl.at(0.0, 0.5, 0.0)).length(); let mut pts: Vec<[f32; 2]> = vec![];
    for s in line.windows(2) { let d = ((s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1])) * size; let n = (d / 25.0).ceil().max(1.0) as i32; for i in 0..n { let t = i as f32 / n as f32; pts.push([s[0][0] + (s[1][0] - s[0][0]) * t, s[0][1] + (s[1][1] - s[0][1]) * t]); } }
    pts.push(*line.last().unwrap());
    let inn = |p: &[f32; 2]| (-0.001..=1.001).contains(&p[0]) && (-0.001..=1.001).contains(&p[1]);
    let pos: Vec<Option<Vec3>> = pts.iter().map(|p| { let (la, lo) = pl.geo(p[0], p[1]); (inn(p) && clear(la, lo)).then(|| pl.at(p[0], p[1], height(la, lo) + lift)) }).collect();
    let mut along = 0.0f32; let mut prev: Option<(u32, Vec3)> = None;
    for i in 0..pts.len() {
        let Some(c) = pos[i] else { prev = None; continue };
        let (a, b) = (pos[i.saturating_sub(1)].unwrap_or(c), pos[(i + 1).min(pts.len() - 1)].unwrap_or(c)); let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::X); let s = Vec3::new(-d.z, 0.0, d.x) * w * 0.5;
        if let Some((_, q)) = prev { along += (c - q).length(); }
        let bi = m.v.len() as u32; let side = |s: Vec3| { let p = c + s; p }; m.vert(side(-s), Vec3::Y, Vec2::new(0.0, along / 12.0), mm, 1.0); m.vert(side(s), Vec3::Y, Vec2::new(1.0, along / 12.0), mm, 1.0);
        if let Some((j, _)) = prev { m.i.extend_from_slice(&[j, j + 1, bi, j + 1, bi + 1, bi]); }
        prev = Some((bi, c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(n: u64, out: &mut Vec<u8>) { let mut n = n; loop { let b = (n & 0x7f) as u8; n >>= 7; if n == 0 { out.push(b); break; } out.push(b | 0x80); } }
    fn field(f: u64, d: &[u8], out: &mut Vec<u8>) { v(f << 3 | 2, out); v(d.len() as u64, out); out.extend_from_slice(d); }
    fn tile() -> Vec<u8> {
        let zz = |n: i64| ((n << 1) ^ (n >> 63)) as u64; let mut geo = vec![]; v(9, &mut geo); v(zz(1000), &mut geo); v(zz(1000), &mut geo); v(26, &mut geo); for (x, y) in [(40, 0), (0, 30), (-40, 0)] { v(zz(x), &mut geo); v(zz(y), &mut geo); } v(15, &mut geo);
        let mut f = vec![]; field(2, &[0, 0], &mut f); v(3 << 3, &mut f); v(3, &mut f); field(4, &geo, &mut f);
        let mut val = vec![]; v(5 << 3, &mut val); v(9, &mut val);
        let mut l = vec![]; field(1, b"building", &mut l); field(2, &f, &mut l); field(3, b"render_height", &mut l); field(4, &val, &mut l); v(5 << 3, &mut l); v(4096, &mut l);
        let mut t = vec![]; field(3, &l, &mut t); t
    }
    #[test]
    fn reads_a_tile_and_builds_the_house() {
        let t = prepare(&tile()); assert_eq!(t.buildings.len(), 1); let b = &t.buildings[0]; assert_eq!((b.0[0].len(), b.1), (4, 9.0));
        let k = Key { z: 14, x: 8475, y: 5821 }; let (m, _) = build(k, &t, &|_, _| 400.0, &|_, _| [0.5, 0.3, 0.2], &|_, _| true, &|_, _| true, 1 << 20);
        let hi = m.v.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max); let lo = m.v.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min);
        assert!((396.0..398.0).contains(&lo) && (407.0..412.5).contains(&hi), "{lo} {hi}"); assert!(m.i.len() % 3 == 0);
        // every wall faces away from the middle
        let c = m.v.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / m.v.len() as f32;
        for v in m.v.iter().filter(|v| v.nrm[1] == 0.0 && v.layer == HOUSE as f32) { assert!((Vec3::from(v.pos) - c).dot(Vec3::from(v.nrm)) > 0.0); }
    }
    #[test]
    fn broken_tiles_do_no_harm() { let t = tile(); for n in 0..t.len() { prepare(&t[..n]); let mut b = t.clone(); b[n] ^= 0x55; prepare(&b); } }
    #[test]
    fn triangles_cover_shapes_with_holes() {
        let sq = |a: f32, b: f32| vec![Vec2::new(a, a), Vec2::new(b, a), Vec2::new(b, b), Vec2::new(a, b)];
        let ar = |t: &[[Vec2; 3]]| t.iter().map(|t| (t[1] - t[0]).perp_dot(t[2] - t[0]).abs() / 2.0).sum::<f32>();
        assert!((ar(&triangulate(&[sq(0.0, 10.0)])) - 100.0).abs() < 1e-3); assert!((ar(&triangulate(&[sq(0.0, 10.0), sq(3.0, 6.0)])) - 91.0).abs() < 1e-2);
        let l = vec![Vec2::ZERO, Vec2::new(4.0, 0.0), Vec2::new(4.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 4.0), Vec2::new(0.0, 4.0)]; assert!((ar(&triangulate(&[l])) - 7.0).abs() < 1e-3);
    }
    #[test]
    fn rings_are_cut_at_the_tile_edge() { let c = clip(&vec![[-0.5, 0.2], [0.5, 0.2], [0.5, 0.8], [-0.5, 0.8]]); assert!((area2(&c) / 2.0 - 0.3).abs() < 1e-5 && c.iter().all(|p| p[0] >= 0.0)); }
}
