//! What stands on the ground: real buildings and roads, trees where the photo or the map shows woods, airport buildings,
//! signs, windsocks, parked planes and all the lights of a runway. Made on other threads, one map square at a time.
use crate::airports::{Airports, Runway};
use crate::draw2d::{Canvas, Contour};
use crate::geo::*;
use crate::osm::{self, Place};
use crate::render::{SInst, Sprite, ThingDraw, Upload};
use crate::terrain::{self, Dem, Key, Sat, Terrain, GRID};
use crate::texgen::GLOW;
use crate::things::{self, SMesh};
use glam::{DMat3, DQuat, DVec3, Vec3};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

// shapes that are always there
pub const CONIFER: u64 = 1;
pub const LEAFY: u64 = 2;
pub const LEAFY_FAR: u64 = 3;
pub const HOUSE: u64 = 4;
pub const POLE: u64 = 5;
pub const SOCK: u64 = 6;
pub const CRATE: u64 = 7;
pub const CHUTE: u64 = 8;
pub const RING: u64 = 9;
pub const RING_BIG: u64 = 10;
pub const LORRY: u64 = 11; // 11, 12, 13
pub const BIRD: u64 = 14; // 14..18: four points of the wing beat
pub const BALLOON: u64 = 20; // 20..25
const FIRST_FREE: u64 = 100;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Detail { pub trees: f64, pub reach: f64, pub map: bool, pub most: usize, pub zmax: u8 } // metres between trees, how far, real buildings
pub fn detail(quality: u8, zmax: u8) -> Detail { match quality { 0 => Detail { trees: 30.0, reach: 1800.0, map: false, most: 60_000, zmax }, 1 => Detail { trees: 21.0, reach: 2600.0, map: true, most: 220_000, zmax }, 2 => Detail { trees: 15.5, reach: 3600.0, map: true, most: 420_000, zmax }, _ => Detail { trees: 12.5, reach: 5200.0, map: true, most: 800_000, zmax } } }

#[derive(Clone)]
pub struct Parked { pub lat: f64, pub lon: f64, pub h: f64, pub hdg: f64, pub big: bool, pub seed: f64 }
struct Job { key: Key, sat: Arc<Sat>, dem: Arc<Dem>, dem_key: Key, d: Detail }
struct Made { key: Key, mesh: SMesh, roads: SMesh, trees: [Vec<SInst>; 2], blocks: [Vec<Block>; 2], houses: Vec<SInst>, parked: Vec<Parked>, big: usize, mapped: bool }
#[derive(Clone, Copy)]
struct Block { first: u32, n: u32, centre: DVec3, radius: f64 } // trees that stand together
struct Cell { frame: Frame, draws: Vec<(u8, u64, u64)>, blocks: [Vec<Block>; 2], parked: Vec<Parked>, big: usize, mapped: bool, ready: bool, last: u64, retry: u64 } // kind: 0 buildings, 1 roads, 2 conifers, 3 broadleaf, 4 houses
struct Field { frame: Frame, mesh: u64, socks: Vec<DVec3>, parked: Vec<Parked>, last: u64 }

pub struct Scenery {
    pub uploads: Vec<Upload>, next: u64, cells: HashMap<Key, Cell>, fields: HashMap<usize, Field>,
    jobs: Sender<Job>, done: Receiver<Made>, pub waiting: usize, tick: u64, pub d: Detail,
}
/// the ground of one map square exactly as it is drawn, so that nothing floats or sinks
struct Ground { h: Vec<f32>, n: usize }
impl Ground {
    fn new(k: Key, dem: &Dem, dk: Key, ap: &Airports, zmax: u8) -> Ground {
        let n = if zmax >= 15 { GRID * 2 } else if zmax == 14 { GRID } else { GRID / 2 }; let (b, margin) = (k.bounds(), terrain::flat(k.size(), n)); let mut h = Vec::with_capacity((n + 1) * (n + 1));
        for j in 0..=n { let lat = tile_lat(k.y as f64 + j as f64 / n as f64, k.z); for i in 0..=n { let lon = lerp(b.2, b.3, i as f64 / n as f64); h.push(terrain::blend_runways(terrain::sample_dem(dem, dk, lat, lon).max(0.0), lat, lon, ap, margin) as f32); } }
        Ground { h, n }
    }
    fn at(&self, u: f64, v: f64) -> f64 {
        let n = self.n; let (x, y) = ((u * n as f64).clamp(0.0, n as f64 - 1e-6), (v * n as f64).clamp(0.0, n as f64 - 1e-6)); let (i, j) = (x as usize, y as usize); let (fx, fy) = (x - i as f64, y - j as f64);
        let q = |a: usize, b: usize| self.h[(j + b) * (n + 1) + i + a] as f64;
        if fx + fy < 1.0 { q(0, 0) + fx * (q(1, 0) - q(0, 0)) + fy * (q(0, 1) - q(0, 0)) } else { q(1, 1) + (1.0 - fx) * (q(0, 1) - q(1, 1)) + (1.0 - fy) * (q(1, 0) - q(1, 1)) }
    }
}

fn make(j: &Job, ap: &Airports, agent: &ureq::Agent) -> Made {
    let k = j.key; let pl = Place::new(k); let b = k.bounds(); let g = Ground::new(k, &j.dem, j.dem_key, ap, j.d.zmax);
    let uv = |la: f64, lo: f64| ((lo - b.2) / (b.3 - b.2), tile_yf(la, k.z) - k.y as f64);
    let height = |la: f64, lo: f64| { let (u, v) = uv(la, lo); g.at(u, v) };
    let runways: Vec<&Runway> = { let c = k.centre(); ap.runways_near(c.0, c.1, 2500.0) };
    let clear = |la: f64, lo: f64, side: f64, end: f64| runways.iter().all(|r| { let (a, c) = r.local(la, lo); a.abs() > r.len / 2.0 + end || c.abs() > r.width / 2.0 + side });
    let px = &j.sat.mips[0];
    let photo = |u: f32, v: f32| -> [f32; 3] { let (x, y) = (((u * 256.0) as usize).min(255), ((v * 256.0) as usize).min(255)); let i = (y * 256 + x) * 4; [px[i] as f32 / 255.0, px[i + 1] as f32 / 255.0, px[i + 2] as f32 / 255.0] };
    let bytes = if j.d.map { osm::fetch(agent, k) } else { None }; let mapped = bytes.is_some();
    let t = bytes.map(|b| osm::prepare(&b)).unwrap_or_default();
    let (mesh, roads) = osm::build(k, &t, &height, &photo, &|la, lo| clear(la, lo, 8.0, 30.0), &|la, lo| clear(la, lo, 0.5, 0.0), j.d.most);
    // a small picture of what is where: woods in red, buildings and roads in green, aprons in blue
    const M: usize = 256; let mut cv = Canvas::new(M, M, [0.0; 3], 0.0); let sc = |c: &Contour| -> Contour { c.iter().map(|p| [p[0] * M as f32, p[1] * M as f32]).collect() };
    for w in &t.woods { let s: Vec<Contour> = w.iter().map(&sc).collect(); cv.fill(&s, [1.0, 0.0, 0.0], 1.0, 0.0); }
    for a in &t.aprons { let s: Vec<Contour> = a.iter().map(&sc).collect(); cv.fill(&s, [0.0, 0.0, 1.0], 1.0, 0.0); }
    for (r, _, _) in &t.buildings { cv.fill(&[sc(&r[0])], [0.0, 1.0, 0.0], 1.0, 0.0); }
    for (l, w) in &t.roads { for s in l.windows(2) { cv.line([s[0][0] * M as f32, s[0][1] * M as f32], [s[1][0] * M as f32, s[1][1] * M as f32], (w / 6.5).max(1.2), [0.0, 1.0, 0.0], 1.0); } }
    let what = |u: f64, v: f64| cv.px[((v * M as f64) as usize).min(M - 1) * M + ((u * M as f64) as usize).min(M - 1)];
    // ---- trees
    let size = k.size(); let n = (size / j.d.trees) as i32; let cold = k.centre().0.abs() > 56.0; let mut trees = [vec![], vec![]]; let mut houses = vec![];
    for y in 0..n { for x in 0..n {
        let (sx, sy) = ((k.x as i32).wrapping_mul(1031).wrapping_add(x), (k.y as i32).wrapping_mul(769).wrapping_add(y)); let r = |s: i32| hash2(sx.wrapping_add(s * 7919), sy.wrapping_sub(s * 104_729));
        let (u, v) = ((x as f64 + 0.1 + 0.8 * r(1)) / n as f64, (y as f64 + 0.1 + 0.8 * r(2)) / n as f64);
        let m = what(u, v); if m[1] > 0.25 || m[2] > 0.3 { continue; }
        let c = photo(u as f32, v as f32); let (lum, veg) = (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11, c[1] - 0.5 * (c[0] + c[2])); let blue = c[2] > c[0] + 0.05 && c[2] > c[1];
        if blue { continue; }
        let wood = m[0] > 0.5 && lum < 0.5; let dark = lum < 0.27 && veg > 0.0; let garden = veg > 0.0 && lum < 0.42 && r(3) < 0.05;
        let (la, lo) = pl.geo(u as f32, v as f32); let h = g.at(u, v);
        if h < 0.6 || h > 2250.0 { continue; }
        if !(wood || dark || garden) {
            // without a map: houses where the photo looks like a town
            if !mapped && r(4) < 0.14 && (c[0] - c[2]).abs() < 0.09 && (0.3..0.62).contains(&lum) && (g.at(u + 0.008, v) - h).abs() < 4.0 && (g.at(u, v + 0.008) - h).abs() < 4.0 && clear(la, lo, 130.0, 500.0) {
                let w = 9.0 + 9.0 * r(5) as f32; let tint = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]; let p = pl.at(u as f32, v as f32, h - 0.1);
                houses.push(SInst { pos: p.to_array(), yaw: (r(6) * 6.28) as f32, scale: [w, if r(7) < 0.2 { 9.0 } else { 5.2 }, w * 0.72], seed: r(8) as f32, t1: tint([0xf2ede2, 0xe9e1cf, 0xe6d8c0, 0xdcd3c3, 0xf0e4d4][(r(9) * 5.0) as usize % 5]), t2: tint([0xc06a4c, 0xa95a42, 0x8a8d92, 0x9b9693][(r(10) * 4.0) as usize % 4]) });
            }
            continue;
        }
        if !clear(la, lo, 90.0, 750.0) && !(wood && clear(la, lo, 60.0, 250.0)) { continue; }
        let steep = ((g.at((u + 0.006).min(1.0), v) - h).abs()).max((g.at(u, (v + 0.006).min(1.0)) - h).abs()); if steep > 14.0 { continue; }
        let fir = cold || h > 1100.0 && r(5) < 0.85 || r(5) < if k.centre().0.abs() < 30.0 { 0.03 } else { 0.3 };
        let tall = if fir { 13.0 + 12.0 * r(6) } else { 8.0 + 9.0 * r(6) } * if h > 1700.0 { 0.6 } else { 1.0 }; let wide = tall * if fir { 0.9 + 0.25 * r(7) } else { 1.0 + 0.35 * r(7) };
        // the colour of the photo, made lighter: near by a tree is brighter than a wood seen from space
        let l = 0.75 + 0.5 * r(8) as f32; let base = if fir { [0.20, 0.31, 0.19] } else { [0.33, 0.46, 0.20] }; let q = |i: usize| (((base[i] * 0.65 + c[i] * 0.62) * l).clamp(0.0, 1.0) * 255.0) as u8;
        trees[if fir { 0 } else { 1 }].push(SInst { pos: pl.at(u as f32, v as f32, h - 0.3).to_array(), yaw: (r(9) * 6.28) as f32, scale: [wide as f32, tall as f32, wide as f32], seed: r(10) as f32, t1: [q(0), q(1), q(2), 255], t2: [255; 4] });
    } }
    // trees that stand together one after the other, and mixed inside each block, so that a part of a block is an even part of the wood
    const B: f32 = 280.0; let block = |t: &SInst| ((t.pos[2] / B).floor() as i32, (t.pos[0] / B).floor() as i32); let mut blocks = [vec![], vec![]];
    for (l, out) in trees.iter_mut().zip(&mut blocks) {
        l.sort_by(|a, b| block(a).cmp(&block(b)).then(((a.seed * 7919.0) % 1.0).total_cmp(&((b.seed * 7919.0) % 1.0))));
        let mut i = 0; while i < l.len() { let k = block(&l[i]); let mut e = i; let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN); while e < l.len() && block(&l[e]) == k { let p = Vec3::from(l[e].pos); lo = lo.min(p); hi = hi.max(p); e += 1; } out.push(Block { first: i as u32, n: (e - i) as u32, centre: ((lo + hi) / 2.0).as_dvec3(), radius: (hi - lo).length() as f64 / 2.0 + 25.0 }); i = e; }
    }
    // ---- places for parked planes: on aprons, away from buildings and runways
    let mut parked: Vec<Parked> = vec![]; let q = (size / 24.0) as i32;
    for y in 0..q { for x in 0..q { let (u, v) = ((x as f64 + 0.5) / q as f64, (y as f64 + 0.5) / q as f64); let free = |r: f64, want: f32| (0..8).all(|i| { let a = i as f64 * 0.785; let m = what((u + a.cos() * r / size).clamp(0.0, 1.0), (v + a.sin() * r / size).clamp(0.0, 1.0)); m[1] < 0.1 && m[2] > want });
        if what(u, v)[2] < 0.9 || !free(11.0, 0.5) { continue; } let big = free(24.0, 0.6); let (la, lo) = pl.geo(u as f32, v as f32); if !clear(la, lo, 75.0, 60.0) { continue; }
        let s = hash2(x + k.x as i32, y + k.y as i32); if s > if big { 0.55 } else { 0.35 } { continue; }
        if parked.iter().any(|p| dist(p.lat, p.lon, la, lo) < if p.big || big { 58.0 } else { 26.0 }) { continue; }
        let hdg = runways.iter().min_by(|a, b| a.local(la, lo).1.abs().total_cmp(&b.local(la, lo).1.abs())).map(|r| r.hdg1 + if r.local(la, lo).1 > 0.0 { -90.0 } else { 90.0 } + 14.0 * (s - 0.3)).unwrap_or(s * 360.0);
        parked.push(Parked { lat: la, lon: lo, h: g.at(u, v), hdg, big, seed: hash2(x * 31 + 5, y * 17 + 3) }); } }
    Made { key: k, mesh, roads, trees, blocks, houses, parked, big: t.buildings.iter().filter(|b| { let c = &b.0[0]; let n = c.len(); (0..n).map(|i| c[i][0] * c[(i + 1) % n][1] - c[(i + 1) % n][0] * c[i][1]).sum::<f32>().abs() / 2.0 * (size * size) as f32 > 500.0 }).count(), mapped }
}

impl Scenery {
    pub fn new(ap: Arc<Airports>, threads: usize) -> Scenery {
        let (jobs, jr) = channel::<Job>(); let (dt, done) = channel::<Made>(); let jr = Arc::new(Mutex::new(jr));
        for i in 0..threads { let (jr, dt, ap) = (jr.clone(), dt.clone(), ap.clone());
            let _ = std::thread::Builder::new().name(format!("scenery-{i}")).spawn(move || { let agent = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(8)).timeout(std::time::Duration::from_secs(25)).user_agent("FlyingSimulator/1.0 (+https://flying-simulator.onrender.com)").build();
                loop { let j = { jr.lock().unwrap().recv() }; let Ok(j) = j else { return }; if dt.send(make(&j, &ap, &agent)).is_err() { return; } } }); }
        let mut uploads = vec![]; let mut put = |id: u64, m: SMesh| uploads.push(Upload::Mesh(id, m.v, m.i));
        put(CONIFER, things::conifer()); put(LEAFY, things::broadleaf(true)); put(LEAFY_FAR, things::broadleaf(false)); put(HOUSE, things::house()); put(POLE, things::sock_pole()); put(SOCK, things::sock()); put(CRATE, things::crate_box()); put(CHUTE, things::chute()); put(RING, things::ring(0.1)); put(RING_BIG, things::ring(0.06));
        for i in 0..3 { put(LORRY + i, things::lorry(i as u32)); } for i in 0..4 { put(BIRD + i, things::bird([1.0, 0.3, -0.7, 0.3][i as usize])); } for i in 0..5 { put(BALLOON + i, things::balloon(i as usize)); }
        Scenery { uploads, next: FIRST_FREE, cells: HashMap::new(), fields: HashMap::new(), jobs, done, waiting: 0, tick: 0, d: detail(2, 15) }
    }
    fn id(&mut self) -> u64 { self.next += 1; self.next }
    /// forget everything (the detail was changed)
    pub fn clear(&mut self) { for (_, c) in self.cells.drain() { for d in &c.draws { if d.1 >= FIRST_FREE { self.uploads.push(Upload::Drop(d.1)); } if d.2 != 0 { self.uploads.push(Upload::Drop(d.2)); } } } for (_, f) in self.fields.drain() { self.uploads.push(Upload::Drop(f.mesh)); } self.waiting = 0; }

    /// bring the squares round the viewer up to date and list what to draw
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, t: &mut Terrain, ap: &Airports, fr: &Frame, cam: DVec3, lat: f64, lon: f64, agl: f64, d: Detail, wind: (f64, f64), time: f64, out: &mut Vec<ThingDraw>) {
        self.tick += 1;
        if d != self.d { self.clear(); self.d = d; }
        while let Ok(m) = self.done.try_recv() {
            self.waiting = self.waiting.saturating_sub(1);
            if !self.cells.get(&m.key).is_some_and(|c| !c.ready) { continue; }
            let mut draws = vec![];
            for (kind, sm) in [(0u8, m.mesh), (1, m.roads)] { if !sm.i.is_empty() { let id = self.id(); self.uploads.push(Upload::Mesh(id, sm.v, sm.i)); draws.push((kind, id, 0)); } }
            let [fir, leafy] = m.trees; for (kind, mesh, l) in [(2u8, CONIFER, fir), (3, LEAFY, leafy), (4, HOUSE, m.houses)] { if !l.is_empty() { let id = self.id(); self.uploads.push(Upload::Inst(id, l)); draws.push((kind, mesh, id)); } }
            let c = self.cells.get_mut(&m.key).unwrap(); c.draws = draws; c.blocks = m.blocks; c.parked = m.parked; c.big = m.big; c.mapped = m.mapped; c.ready = true; c.retry = self.tick + 3600;
        }
        // squares in reach, the nearest first
        let here = Key::at(lat, lon, terrain::SAT_MAX_Z); let size = here.size(); let reach = d.reach * (1.0 - smooth(1500.0, 5000.0, agl)); let r = (reach / size).ceil() as i32;
        let mut want: Vec<(f64, Key)> = vec![];
        if agl < 5000.0 { for y in -r..=r { for x in -r..=r { let m = 1i32 << here.z; let (kx, ky) = ((here.x as i32 + x).rem_euclid(m), here.y as i32 + y); if ky < 0 || ky >= m { continue; } let k = Key { z: here.z, x: kx as u32, y: ky as u32 }; let b = k.bounds(); let dd = dist(lat, lon, lat.clamp(b.1, b.0), lon.clamp(b.2, b.3)); if dd < reach { want.push((dd, k)); } } } }
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (dd, k) in &want {
            if let Some(c) = self.cells.get_mut(k) {
                c.last = self.tick;
                let far = *dd; let rot = fr.basis() * c.frame.basis().transpose(); let pos = fr.to_local(c.frame.origin);
                for (kind, mesh, inst) in &c.draws {
                    if *kind == 2 || *kind == 3 {
                        for b in &c.blocks[*kind as usize - 2] {
                            let mid = rot * b.centre; let dd = ((pos + mid - cam).length() - b.radius * 0.7).max(0.0); if dd > d.reach { continue; }
                            let part = if dd < 900.0 { 1.0 } else if dd < 2000.0 { 0.62 } else { 0.4 };
                            out.push(ThingDraw { inst: *inst, centre: mid, cast: dd < 650.0, range: (b.first, ((b.n as f64 * part).ceil() as u32).max(1)), ..ThingDraw::one(if *kind == 3 && dd > 240.0 { LEAFY_FAR } else { *mesh }, rot, pos, b.radius) });
                        }
                        continue;
                    }
                    out.push(ThingDraw { inst: *inst, cast: *kind != 1 && far < 900.0, ..ThingDraw::one(*mesh, rot, pos, size * 0.75 + 300.0) });
                }
                continue;
            }
            if self.waiting >= 4 { continue; }
            // only from the finest photo and heights: later they would not change any more
            let (sk, dk) = (*k, Terrain::dem_key(*k)); let (Some(s), Some(e)) = (t.sat.get(&sk).map(|e| e.0.clone()), t.dem.get(&dk).map(|e| e.0.clone())) else { t.request(*k, false); continue };
            self.cells.insert(*k, Cell { frame: Place::new(*k).frame, draws: vec![], blocks: [vec![], vec![]], parked: vec![], big: 0, mapped: false, ready: false, last: self.tick, retry: 0 });
            let _ = self.jobs.send(Job { key: *k, sat: s, dem: e, dem_key: dk, d }); self.waiting += 1;
        }
        if self.cells.len() > 90 { let tick = self.tick; let old: Vec<Key> = self.cells.iter().filter(|(_, c)| c.ready && tick - c.last > 900).map(|e| *e.0).collect(); for k in old { let c = self.cells.remove(&k).unwrap(); for d in &c.draws { if d.1 >= FIRST_FREE { self.uploads.push(Upload::Drop(d.1)); } if d.2 != 0 { self.uploads.push(Upload::Drop(d.2)); } } } }
        self.fields_update(t, ap, fr, lat, lon, wind, time, out);
    }

    /// signs, windsocks and (where the map knows none) hangars, a terminal and a tower at the airports near by
    #[allow(clippy::too_many_arguments)]
    fn fields_update(&mut self, t: &mut Terrain, ap: &Airports, fr: &Frame, lat: f64, lon: f64, wind: (f64, f64), time: f64, out: &mut Vec<ThingDraw>) {
        for i in ap.near(lat, lon, 11_000.0) {
            let a = &ap.list[i];
            if !self.fields.contains_key(&i) {
                // wait for the map: it knows whether there are real buildings here
                let k = Key::at(a.lat, a.lon, terrain::SAT_MAX_Z);
                let big = if self.d.map { let mut n = 0; let mut all = true; for y in -1i32..=1 { for x in -1i32..=1 { match self.cells.get(&Key { z: k.z, x: (k.x as i32 + x) as u32, y: (k.y as i32 + y) as u32 }) { Some(c) if c.ready => n += c.big, _ => if x == 0 && y == 0 { all = false } } } } if !all { continue; } n } else { 0 };
                let Some(_) = t.raw_height(a.lat, a.lon) else { continue };
                let f = build_field(ap, i, big < 3); let id = self.id(); self.uploads.push(Upload::Mesh(id, f.0.v, f.0.i));
                self.fields.insert(i, Field { frame: Frame::new(a.lat, a.lon), mesh: id, socks: f.1, parked: f.2, last: self.tick });
            }
            let f = self.fields.get_mut(&i).unwrap(); f.last = self.tick;
            let rot = fr.basis() * f.frame.basis().transpose(); let pos = fr.to_local(f.frame.origin);
            out.push(ThingDraw::one(f.mesh, rot, pos, 4500.0));
            // windsocks: stiff in a strong wind, hanging in a calm
            let k = smooth(0.0, 9.0, wind.0); let droop = lerp(-1.25, -0.08, k) + (time * (2.0 + k * 5.0)).sin() * 0.05 * (0.3 + k); let to = (90.0 - (wind.1 + 180.0)) * DEG + (time * 1.7).sin() * 0.08;
            if dist(lat, lon, a.lat, a.lon) < 6000.0 { for s in &f.socks { let p = pos + rot * *s; out.push(ThingDraw::one(POLE, rot, p, 8.0)); let q = DMat3::from_quat(DQuat::from_rotation_y(to) * DQuat::from_rotation_z(droop)); out.push(ThingDraw::one(SOCK, rot * q, p + rot * (DVec3::new(0.0, 5.7, 0.0) + q * DVec3::new(0.3, 0.0, 0.0)), 8.0)); } }
        }
        let tick = self.tick; let old: Vec<usize> = self.fields.iter().filter(|e| tick - e.1.last > 1200).map(|e| *e.0).collect(); for i in old { let f = self.fields.remove(&i).unwrap(); self.uploads.push(Upload::Drop(f.mesh)); }
    }
    /// parked planes near a point
    pub fn parked(&self, lat: f64, lon: f64, reach: f64) -> Vec<&Parked> { let mut v: Vec<(f64, &Parked)> = self.cells.values().flat_map(|c| c.parked.iter()).chain(self.fields.values().flat_map(|f| f.parked.iter())).map(|p| (dist(lat, lon, p.lat, p.lon), p)).filter(|p| p.0 < reach).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); v.into_iter().map(|p| p.1).collect() }
}

/// one mesh for everything fixed at an airport, and where its windsocks stand
fn build_field(ap: &Airports, i: usize, buildings: bool) -> (SMesh, Vec<DVec3>, Vec<Parked>) {
    let mut parked = vec![];
    let a = &ap.list[i]; let fr = Frame::new(a.lat, a.lon); let mut m = SMesh::default(); let mut socks = vec![];
    let put = |m: &mut SMesh, rw: &Runway, along: f64, cross: f64, o: &SMesh, turn: f64| { let (la, lo) = rw.point_at(along, cross); let p = fr.from_geo(la, lo, rw.elev_at(along)).as_vec3(); m.add(o, p, (-(rw.hdg1 + turn) * DEG) as f32); };
    const W3: [f32; 3] = [1.0; 3]; let red = [0.78, 0.12, 0.12]; let black = [0.05, 0.055, 0.06]; let yellow = [0.95, 0.78, 0.1];
    for rw in a.runways.iter().take(6) {
        let (w, l) = (rw.width / 2.0, rw.len / 2.0);
        for d in [1.0, -1.0] {
            let (la, lo) = rw.point_at(d * (-l + 260.0), -d * (w + 45.0)); socks.push(fr.from_geo(la, lo, rw.elev_at(d * (-l + 260.0))));
            let name = if d > 0.0 { format!("{}-{}", rw.id1, rw.id2) } else { format!("{}-{}", rw.id2, rw.id1) };
            put(&mut m, rw, d * (-l + 25.0), d * (w + 14.0), &things::sign(&name, red, W3), if d > 0.0 { 180.0 } else { 0.0 });
            if !rw.grass { // the four lamps that show the right way down
                for k in 0..4 { let b = things::mat([0.95, 0.45, 0.12], crate::texgen::METAL, 1.0); let mut s = SMesh::default(); s.boxy(Vec3::new(0.0, 0.0, 0.0), glam::Vec2::new(0.55, 0.4), 0.55, &b, &b); put(&mut m, rw, d * (-l + 300.0), -d * (w + 15.0 + k as f64 * 9.0), &s, 0.0); } }
        }
        if rw.len > 1500.0 { let mut k = 1; let mut x = l - 304.8; while x > -l + 600.0 && k <= 9 { let s = things::sign(&k.to_string(), black, W3); put(&mut m, rw, x, w + 12.0, &s, 180.0); put(&mut m, rw, -x, -w - 12.0, &s, 0.0); k += 1; x -= 304.8; } }
        if !rw.grass && rw.len > 1200.0 { for (j, c) in ["A", "B", "C"].iter().enumerate() { let s = things::sign(c, black, yellow); put(&mut m, rw, -l + rw.len * (0.1 + 0.4 * j as f64), w + 26.0, &s, 180.0); } }
    }
    if buildings {
        let rw = a.runways.iter().max_by(|x, y| x.len.total_cmp(&y.len)).unwrap(); let free = |al: f64, cr: f64, r: f64| { let (la, lo) = rw.point_at(al, cr); a.runways.iter().all(|q| { let (x, y) = q.local(la, lo); x.abs() > q.len / 2.0 + r + 60.0 || y.abs() > q.width / 2.0 + r + 40.0 }) };
        // the side with more room
        let side = if (-3..=3).filter(|i| free(*i as f64 * 120.0, 190.0, 30.0)).count() >= (-3..=3).filter(|i| free(*i as f64 * 120.0, -190.0, 30.0)).count() { 1.0 } else { -1.0 }; let face = if side > 0.0 { -90.0 } else { 90.0 };
        let big = a.large || rw.len > 2200.0; let c0 = rw.width / 2.0 + if big { 175.0 } else { 105.0 }; let mut al = -rw.len * 0.18;
        let seed = |k: i32| hash2((a.lat * 997.0) as i32 + k * 31, (a.lon * 991.0) as i32 - k * 17);
        if big && free(0.0, side * c0, 60.0) { put(&mut m, rw, 0.0, side * c0, &things::terminal(150.0, 34.0, 13.0), face); al = 150.0; put(&mut m, rw, -170.0, side * (c0 + 10.0), &things::tower(38.0), face); } else if !rw.grass && rw.len > 1100.0 && free(70.0, side * c0, 20.0) { put(&mut m, rw, 70.0, side * (c0 + 12.0), &things::tower(17.0), face); }
        let cols = [[0.80, 0.84, 0.90], [0.86, 0.84, 0.78], [0.55, 0.66, 0.74], [0.78, 0.42, 0.34], [0.62, 0.70, 0.60]];
        for k in 0..if big { 5 } else if rw.grass { 2 } else { 3 } { let (w, l, h) = (26.0 + 20.0 * seed(k), 24.0 + 18.0 * seed(k + 9), 8.0 + 6.0 * seed(k + 4)); let x = if big { al + 30.0 } else { al - 110.0 }; if free(x, side * c0, 24.0) { put(&mut m, rw, x, side * (c0 + 4.0 + l * 0.3), &things::hangar(w as f32, l as f32, h as f32, cols[(seed(k + 2) * 5.0) as usize % 5]), face); } al += w + 16.0; }
        for k in 0..3 { let x = al + 40.0 + k as f64 * 14.0; if free(x, side * (c0 + 20.0), 10.0) { put(&mut m, rw, x, side * (c0 + 20.0), &things::fuel_tank(), 0.0); } }
        for k in 0..4 { put(&mut m, rw, -60.0 + k as f64 * 37.0, side * (c0 - 45.0), &things::lorry(k % 3), 30.0 + 80.0 * k as f64); }
        for k in 0..if big { 7 } else { 5 } { let x = if big { -66.0 + 44.0 * k as f64 } else { -50.0 + 24.0 * k as f64 }; let y = side * (c0 - if big { 52.0 } else { 34.0 }); if k > 2 && seed(k + 40) < 0.25 || !free(x, y, if big { 20.0 } else { 6.0 }) { continue; } let (la, lo) = rw.point_at(x, y); parked.push(Parked { lat: la, lon: lo, h: rw.elev_at(x), hdg: rw.hdg1 + side * 90.0, big: big && k < 4, seed: seed(k + 60) }); }
    }
    (m, socks, parked)
}

/// every lamp of the runways near by as soft points of light
#[allow(clippy::too_many_arguments)]
pub fn runway_lights(ap: &Airports, fr: &Frame, cam: DVec3, geo: (f64, f64, f64), lamp: f32, px: f64, time: f64, out: &mut Vec<Sprite>) {
    let mut add = |p: DVec3, c: [f32; 3], k: f32, least: f64| { let v = p - cam; let d = v.length(); let s = (d * px * 7.0).max(least); let a = k * (1.0 - smooth(9000.0, 16_000.0, d) as f32); if a > 0.02 { out.push(Sprite { pos: v.as_vec3().to_array(), size: s as f32, axis: [0.0; 3], len: 0.0, col: [c[0], c[1], c[2], a], misc: [GLOW as f32, 1.0, 0.0, 0.0] }); } };
    let mut list: Vec<(f64, &Runway)> = ap.runways_near(geo.0, geo.1, 15_000.0).into_iter().map(|r| (dist(geo.0, geo.1, r.clat, r.clon), r)).collect(); list.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (n, (far, rw)) in list.into_iter().enumerate() {
        if n > 7 { break; }
        let (l, w) = (rw.len / 2.0, rw.width / 2.0); let at = |al: f64, cr: f64, h: f64| { let (la, lo) = rw.point_at(al, cr); fr.from_geo(la, lo, rw.elev_at(al) + h) }; let large = rw.len > 1800.0 && !rw.grass;
        for d in [1.0, -1.0] {
            let end = at(-d * l, 0.0, 0.0) - cam; let ahead = at(-d * l + d * 100.0, 0.0, 0.0) - cam - end; let coming = end.dot(ahead) > 0.0; // green seen on the way in, red from the other side
            if lamp > 0.02 {
                for i in -4..=4 { add(at(-d * l - d * 2.0, i as f64 * w / 4.2, 0.4), if coming { [0.25, 1.0, 0.35] } else { [1.0, 0.15, 0.1] }, lamp, 0.7); }
                if large && far < 11_000.0 && coming { for k in 1..=30 { let x = -d * l - d * k as f64 * 30.0; let n = if far > 6000.0 { 0 } else { 2 }; for i in -n..=n { add(at(x, i as f64 * 1.2, 0.6 + k as f64 * 0.05), [1.0, 0.95, 0.8], lamp, 0.6); } } for i in -10..=10 { add(at(-d * l - d * 300.0, i as f64 * 1.5, 1.0), [1.0, 0.95, 0.8], lamp, 0.6); }
                    let k = 30.0 - (time * 2.0).fract() * 30.0; add(at(-d * l - d * k.round().max(1.0) * 30.0, 0.0, 2.0), [1.0, 1.0, 1.0], lamp * 1.6, 5.0); }
            }
            if !rw.grass && far < 12_000.0 && coming { let p = at(-d * l + d * 300.0, -d * (w + 24.0), 1.0) - cam; let hd = p.x.hypot(p.z); let e = (-p.y - hd * hd / (2.0 * R_EARTH) * 0.0).atan2(hd) * RAD; if e > 0.2 { for (i, t) in [3.5, 3.17, 2.83, 2.5].iter().enumerate() { add(at(-d * l + d * 300.0, -d * (w + 15.0 + i as f64 * 9.0), 0.6), if e > *t { [1.0, 1.0, 1.0] } else { [1.0, 0.1, 0.06] }, 1.0, 1.3); } } }
        }
        if lamp > 0.02 { let step = if far > 7000.0 { 120.0 } else { 60.0 }; let mut x = -l + 60.0; while x < l - 30.0 { let c = if l - x.abs() < 600.0 && large { [1.0, 0.85, 0.4] } else { [1.0, 0.97, 0.88] }; for s in [-1.0, 1.0] { add(at(x, s * (w + 1.5), 0.4), c, lamp, 0.6); } if large && far < 5000.0 { add(at(x, 0.0, 0.1), if l - x.abs() < 300.0 { [1.0, 0.25, 0.15] } else { [1.0; 3] }, lamp * 0.6, 0.35); } x += step; }
            if rw.len > 1000.0 && far < 4000.0 { let mut x = -l; while x < l { add(at(x, w + 90.0, 0.3), [0.15, 0.35, 1.0], lamp * 0.8, 0.5); x += 50.0; } } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn airports_get_signs_socks_and_buildings() {
        let ap = Airports::load();
        for id in ["LSZH", "LSGG", "KSFO", "LSZB"] { let Some(i) = ap.list.iter().position(|a| a.ident == id) else { continue }; let n = ap.list[i].runways.len().min(6); let (with, socks, _) = build_field(&ap, i, true); let (without, _, _) = build_field(&ap, i, false); assert_eq!(socks.len(), n * 2); assert!(with.i.len() > without.i.len() + 300 && without.i.len() > 200, "{id}"); }
    }
    #[test]
    fn ground_matches_the_drawn_mesh() {
        let ap = Airports::load(); let k = Key { z: 14, x: 8475, y: 5821 }; let dem = Dem { h: (0..65536).map(|i| ((i % 256) as f32 * 0.7).sin() * 30.0 + 900.0 + (i / 256) as f32).collect() }; let g = Ground::new(k, &dem, Terrain::dem_key(k), &ap, 15);
        for c in k.children() { let m = terrain::build_mesh(c, Some((Terrain::dem_key(k), Arc::new(Dem { h: dem.h.clone() }))), &ap); for i in [0usize, 40, 500, 900] { let p = DVec3::from(glam::Vec3::from(m.verts[i].pos).as_dvec3()) + m.centre; let (la, lo, h) = from_ecef(p); let b = k.bounds(); let q = g.at((lo - b.2) / (b.3 - b.2), tile_yf(la, 14) - k.y as f64); assert!((q - h).abs() < 0.3, "{q} {h}"); } }
    }
    #[test]
    fn night_runways_shine() { let ap = Airports::load(); let a = ap.by_ident("LSZH").unwrap(); let fr = Frame::new(a.lat, a.lon); let cam = fr.from_geo(a.lat - 0.05, a.lon, a.elev + 400.0); let mut v = vec![]; runway_lights(&ap, &fr, cam, (a.lat - 0.05, a.lon, a.elev + 400.0), 1.0, 0.001, 1.0, &mut v); assert!(v.len() > 400 && v.len() < 6000, "{}", v.len()); v.clear(); runway_lights(&ap, &fr, cam, (a.lat - 0.05, a.lon, a.elev + 400.0), 0.0, 0.001, 1.0, &mut v); assert!(v.len() < 60, "{}", v.len()); }
}
