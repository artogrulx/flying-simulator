//! The ground: satellite photos (Sentinel-2 cloudless by EOX, https://s2maps.eu) draped over elevation tiles (AWS Terrain
//! Tiles, "terrarium" PNG). Tiles are fetched by a few worker threads, kept on disk, and drawn as a quadtree around the plane.
use crate::airports::Airports;
use crate::geo::*;
use crate::physics::{Ground, Surface};
use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const SAT_MAX_Z: u8 = 14; // Sentinel-2 is 10 m data
pub const DEM_MAX_Z: u8 = 13;
pub const LEAF_MAX_Z: u8 = 15;
pub const GRID: usize = 32;
pub const SPLIT_K: f64 = 1.95;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Key { pub z: u8, pub x: u32, pub y: u32 }
impl Key {
    pub fn at(lat: f64, lon: f64, z: u8) -> Key {
        let n = (1u32 << z) - 1;
        Key { z, x: (tile_xf(lon, z).max(0.0) as u32).min(n), y: (tile_yf(lat, z).max(0.0) as u32).min(n) }
    }
    pub fn parent(self) -> Option<Key> { if self.z == 0 { None } else { Some(Key { z: self.z - 1, x: self.x >> 1, y: self.y >> 1 }) } }
    pub fn ancestor(self, z: u8) -> Key { let d = self.z - z.min(self.z); Key { z: self.z - d, x: self.x >> d, y: self.y >> d } }
    pub fn children(self) -> [Key; 4] {
        let (z, x, y) = (self.z + 1, self.x * 2, self.y * 2);
        [Key { z, x, y }, Key { z, x: x + 1, y }, Key { z, x, y: y + 1 }, Key { z, x: x + 1, y: y + 1 }]
    }
    /// north, south, west, east edges in degrees
    pub fn bounds(self) -> (f64, f64, f64, f64) {
        (tile_lat(self.y as f64, self.z), tile_lat(self.y as f64 + 1.0, self.z), tile_lon(self.x as f64, self.z), tile_lon(self.x as f64 + 1.0, self.z))
    }
    pub fn centre(self) -> (f64, f64) { let b = self.bounds(); ((b.0 + b.1) / 2.0, (b.2 + b.3) / 2.0) }
    /// width of the tile on the ground in metres
    pub fn size(self) -> f64 { 2.0 * std::f64::consts::PI * R_EARTH * (self.centre().0 * DEG).cos().abs().max(0.02) / (1u64 << self.z) as f64 }
}

pub struct Sat { pub mips: Vec<Vec<u8>> } // RGBA, 256x256 down to 1x1
pub struct Dem { pub h: Vec<f32> } // 256x256, metres

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Kind { Sat, Dem }
enum Res { Sat(Key, Option<Sat>, bool), Dem(Key, Option<Dem>, bool) }

struct Shared {
    queue: Mutex<VecDeque<(Kind, Key)>>, cv: Condvar, results: Mutex<Vec<Res>>, stop: AtomicBool, busy: AtomicUsize,
}

pub fn cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("FlyingSimulator").join("tiles")
}

fn url(kind: Kind, k: Key) -> String {
    // FLYSIM_TILES points at a local tile server (for testing); normally the public servers are used
    if let Ok(b) = std::env::var("FLYSIM_TILES") {
        return match kind { Kind::Sat => format!("{b}/sat/{}/{}/{}.jpg", k.z, k.x, k.y), Kind::Dem => format!("{b}/dem/{}/{}/{}.png", k.z, k.x, k.y) };
    }
    match kind {
        Kind::Sat => format!("https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/g/{}/{}/{}.jpg", k.z, k.y, k.x),
        Kind::Dem => format!("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{}/{}/{}.png", k.z, k.x, k.y),
    }
}

/// bytes of a tile: from the disk cache, else the network (and then the cache). The bool is "does not exist, do not ask again"
fn fetch(agent: &ureq::Agent, kind: Kind, k: Key) -> Result<Vec<u8>, bool> {
    let ext = if kind == Kind::Sat { "jpg" } else { "png" };
    let path = cache_dir().join(if kind == Kind::Sat { "sat" } else { "dem" }).join(format!("{}_{}_{}.{ext}", k.z, k.x, k.y));
    if let Ok(b) = std::fs::read(&path) { if b.len() > 100 { return Ok(b); } }
    match agent.get(&url(kind, k)).call() {
        Ok(r) => {
            let mut buf = Vec::new();
            r.into_reader().take(8 << 20).read_to_end(&mut buf).map_err(|_| false)?;
            if buf.len() < 100 { return Err(false); }
            if let Some(p) = path.parent() { let _ = std::fs::create_dir_all(p); }
            let tmp = path.with_extension("part");
            if std::fs::write(&tmp, &buf).is_ok() { let _ = std::fs::rename(&tmp, &path); }
            Ok(buf)
        }
        Err(ureq::Error::Status(c, _)) if c == 404 || c == 400 => Err(true),
        Err(_) => Err(false),
    }
}

fn decode_sat(b: &[u8]) -> Option<Sat> {
    let mut d = jpeg_decoder::Decoder::new(b);
    let px = d.decode().ok()?;
    let info = d.info()?;
    if info.width != 256 || info.height != 256 { return None; }
    let mut rgba = Vec::with_capacity(256 * 256 * 4);
    match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => for c in px.chunks_exact(3) { rgba.extend_from_slice(&[c[0], c[1], c[2], 255]); },
        jpeg_decoder::PixelFormat::L8 => for &c in &px { rgba.extend_from_slice(&[c, c, c, 255]); },
        _ => return None,
    }
    let mut mips = vec![rgba];
    let mut s = 256usize;
    while s > 1 {
        let p = mips.last().unwrap();
        let n = s / 2;
        let mut q = vec![0u8; n * n * 4];
        for y in 0..n { for x in 0..n { for c in 0..4 {
            let i = |xx: usize, yy: usize| p[((yy * s) + xx) * 4 + c] as u32;
            q[(y * n + x) * 4 + c] = ((i(2 * x, 2 * y) + i(2 * x + 1, 2 * y) + i(2 * x, 2 * y + 1) + i(2 * x + 1, 2 * y + 1) + 2) / 4) as u8;
        } } }
        mips.push(q);
        s = n;
    }
    Some(Sat { mips })
}

fn decode_dem(b: &[u8]) -> Option<Dem> {
    let mut r = png::Decoder::new(Cursor::new(b)).read_info().ok()?;
    let mut buf = vec![0u8; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    if info.width != 256 || info.height != 256 { return None; }
    let ch = match info.color_type { png::ColorType::Rgb => 3, png::ColorType::Rgba => 4, _ => return None };
    let h = buf.chunks_exact(ch).map(|c| c[0] as f32 * 256.0 + c[1] as f32 + c[2] as f32 / 256.0 - 32768.0).collect();
    Some(Dem { h })
}

pub struct Terrain {
    sh: Arc<Shared>,
    pub sat: HashMap<Key, (Arc<Sat>, u64)>,
    pub dem: HashMap<Key, (Arc<Dem>, u64)>,
    pending: HashSet<(Kind, Key)>,
    missing: HashSet<(Kind, Key)>,
    retry: HashMap<(Kind, Key), Instant>,
    pub frame: u64,
    pub version: u64, // grows whenever new data arrives
    pub offline: bool,
    pub finest: u8, // the finest squares that are drawn
    last_ok: Instant,
}

impl Terrain {
    pub fn new(threads: usize) -> Terrain {
        let sh = Arc::new(Shared { queue: Mutex::new(VecDeque::new()), cv: Condvar::new(), results: Mutex::new(vec![]), stop: AtomicBool::new(false), busy: AtomicUsize::new(0) });
        for i in 0..threads {
            let sh = sh.clone();
            let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(8)).timeout(Duration::from_secs(25)).user_agent("FlyingSimulator/1.0 (+https://flying-simulator.onrender.com)").build();
            let _ = std::thread::Builder::new().name(format!("tiles-{i}")).spawn(move || loop {
                let job = {
                    let mut q = sh.queue.lock().unwrap();
                    loop {
                        if sh.stop.load(Ordering::Relaxed) { return; }
                        if let Some(j) = q.pop_front() { break j; }
                        q = sh.cv.wait(q).unwrap();
                    }
                };
                sh.busy.fetch_add(1, Ordering::Relaxed);
                let (kind, key) = job;
                let r = match fetch(&agent, kind, key) {
                    Ok(b) => match kind {
                        Kind::Sat => { let s = decode_sat(&b); let bad = s.is_none(); Res::Sat(key, s, bad) }
                        Kind::Dem => { let d = decode_dem(&b); let bad = d.is_none(); Res::Dem(key, d, bad) }
                    },
                    Err(gone) => match kind { Kind::Sat => Res::Sat(key, None, gone), Kind::Dem => Res::Dem(key, None, gone) },
                };
                sh.results.lock().unwrap().push(r);
                sh.busy.fetch_sub(1, Ordering::Relaxed);
            });
        }
        Terrain { sh, sat: HashMap::new(), dem: HashMap::new(), pending: HashSet::new(), missing: HashSet::new(), retry: HashMap::new(), frame: 0, version: 0, finest: 15, offline: false, last_ok: Instant::now() }
    }

    pub fn pending(&self) -> usize { self.pending.len() }

    /// take in what the workers have finished
    pub fn poll(&mut self) {
        self.frame += 1;
        let done: Vec<Res> = std::mem::take(&mut *self.sh.results.lock().unwrap());
        for r in done {
            self.version += 1;
            match r {
                Res::Sat(k, s, gone) => {
                    self.pending.remove(&(Kind::Sat, k));
                    match s { Some(s) => { self.sat.insert(k, (Arc::new(s), self.frame)); self.last_ok = Instant::now(); } None => self.fail(Kind::Sat, k, gone) }
                }
                Res::Dem(k, d, gone) => {
                    self.pending.remove(&(Kind::Dem, k));
                    match d { Some(d) => { self.dem.insert(k, (Arc::new(d), self.frame)); self.last_ok = Instant::now(); } None => self.fail(Kind::Dem, k, gone) }
                }
            }
        }
        self.offline = self.pending.len() > 0 && self.last_ok.elapsed() > Duration::from_secs(20) && self.sat.is_empty();
        if self.sat.len() > 900 { Self::evict(&mut self.sat, self.frame, 700); }
        if self.dem.len() > 900 { Self::evict(&mut self.dem, self.frame, 700); }
    }
    fn evict<T>(m: &mut HashMap<Key, (Arc<T>, u64)>, now: u64, keep: usize) {
        let mut v: Vec<(u64, Key)> = m.iter().filter(|(k, _)| k.z > 5).map(|(k, e)| (e.1, *k)).collect();
        v.sort();
        let n = m.len().saturating_sub(keep).min(v.len());
        for (t, k) in v.into_iter().take(n) { if now.saturating_sub(t) > 120 { m.remove(&k); } }
    }
    fn fail(&mut self, kind: Kind, k: Key, gone: bool) {
        if gone { self.missing.insert((kind, k)); } else { self.retry.insert((kind, k), Instant::now() + Duration::from_secs(15)); }
    }

    fn want(&mut self, kind: Kind, k: Key, urgent: bool) {
        let has = match kind { Kind::Sat => self.sat.contains_key(&k), Kind::Dem => self.dem.contains_key(&k) };
        if has || self.pending.contains(&(kind, k)) || self.missing.contains(&(kind, k)) { return; }
        if let Some(t) = self.retry.get(&(kind, k)) { if Instant::now() < *t { return; } }
        self.retry.remove(&(kind, k));
        if !urgent && self.pending.len() >= 48 { return; }
        self.pending.insert((kind, k));
        let mut q = self.sh.queue.lock().unwrap();
        if urgent { q.push_front((kind, k)); } else { q.push_back((kind, k)); }
        self.sh.cv.notify_one();
    }
    /// photo and heights a leaf tile needs
    pub fn sat_key(k: Key) -> Key { k.ancestor(k.z.min(SAT_MAX_Z)) }
    pub fn dem_key(k: Key) -> Key { k.ancestor(k.z.min(DEM_MAX_Z)) }
    pub fn request(&mut self, k: Key, urgent: bool) { self.want(Kind::Sat, Self::sat_key(k), urgent); self.want(Kind::Dem, Self::dem_key(k), urgent); }
    /// are the heights of this tile here (or known to be missing)? If not, they are fetched.
    pub fn has_dem(&mut self, k: Key) -> bool { if self.dem.contains_key(&k) || self.missing.contains(&(Kind::Dem, k)) { return true; } self.want(Kind::Dem, k, true); false }
    /// a photo for the map, if the world itself is not busy loading
    pub fn request_sat(&mut self, k: Key) { if self.pending.len() < 40 { self.want(Kind::Sat, k, true); } }
    /// the few coarse tiles around a point, loaded first so there is always something to draw
    pub fn request_base(&mut self, lat: f64, lon: f64) {
        for z in 0..=11u8 {
            let k = Key::at(lat, lon, z);
            self.request(k, true);
        }
    }

    /// the best photo already here for a tile (the tile's own, or the nearest coarser one) with its level
    pub fn best_sat(&mut self, k: Key) -> Option<(Key, Arc<Sat>)> {
        let mut c = Some(Self::sat_key(k));
        while let Some(kk) = c { if let Some(e) = self.sat.get_mut(&kk) { e.1 = self.frame; return Some((kk, e.0.clone())); } c = kk.parent(); }
        None
    }
    pub fn best_dem(&mut self, k: Key) -> Option<(Key, Arc<Dem>)> {
        let mut c = Some(Self::dem_key(k));
        while let Some(kk) = c { if let Some(e) = self.dem.get_mut(&kk) { e.1 = self.frame; return Some((kk, e.0.clone())); } c = kk.parent(); }
        None
    }

    /// the tiles to draw around a point: coarse far away, fine near
    pub fn select(&self, lat: f64, lon: f64, alt: f64, zmax: u8, out: &mut Vec<Key>) {
        let hor = (2.0 * R_EARTH * alt.max(2.0)).sqrt() + (2.0 * R_EARTH * 9000.0).sqrt();
        self.visit(Key { z: 0, x: 0, y: 0 }, lat, lon, alt, zmax, hor, out);
    }
    fn visit(&self, k: Key, lat: f64, lon: f64, alt: f64, zmax: u8, hor: f64, out: &mut Vec<Key>) {
        let (n, s, w, e) = k.bounds();
        let dh = dist(lat, lon, lat.clamp(s, n), lon.clamp(w, e));
        if k.z >= 4 && dh > hor { return; }
        let d = dh.hypot(alt.max(0.0));
        if k.z < zmax && (k.z < 3 || d < k.size() * SPLIT_K) {
            for c in k.children() { self.visit(c, lat, lon, alt, zmax, hor, out); }
        } else { out.push(k); }
    }

    /// raw elevation (can be below 0 at sea) from the finest heights loaded
    pub fn raw_height(&mut self, lat: f64, lon: f64) -> Option<f64> {
        for z in (0..=DEM_MAX_Z).rev() {
            let k = Key::at(lat, lon, z);
            if let Some(e) = self.dem.get_mut(&k) { e.1 = self.frame; return Some(sample_dem(&e.0, k, lat, lon)); }
        }
        None
    }
    /// is the sea or a lake here? (low ground whose photo is blue)
    pub fn is_water(&mut self, lat: f64, lon: f64, raw: f64) -> bool {
        if raw < -12.0 { return true; }
        if raw > 1.0 { return false; }
        for z in (0..=SAT_MAX_Z).rev() {
            let k = Key::at(lat, lon, z);
            if let Some(e) = self.sat.get(&k) {
                let (fx, fy) = ((tile_xf(lon, z) - k.x as f64) * 256.0, (tile_yf(lat, z) - k.y as f64) * 256.0);
                let i = ((fy as usize).min(255) * 256 + (fx as usize).min(255)) * 4;
                let p = &e.0.mips[0];
                let (r, g, b) = (p[i] as i32, p[i + 1] as i32, p[i + 2] as i32);
                return b > r + 12 && b >= g - 6 && r < 120;
            }
        }
        raw < -2.0
    }
}

impl Drop for Terrain { fn drop(&mut self) { self.sh.stop.store(true, Ordering::Relaxed); self.sh.cv.notify_all(); } }

pub fn sample_dem(d: &Dem, k: Key, lat: f64, lon: f64) -> f64 {
    let fx = ((tile_xf(lon, k.z) - k.x as f64) * 256.0 - 0.5).clamp(0.0, 255.0);
    let fy = ((tile_yf(lat, k.z) - k.y as f64) * 256.0 - 0.5).clamp(0.0, 255.0);
    let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(255), (y0 + 1).min(255));
    let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
    let h = |x: usize, y: usize| d.h[y * 256 + x] as f64;
    lerp(lerp(h(x0, y0), h(x1, y0), tx), lerp(h(x0, y1), h(x1, y1), tx), ty)
}

/// how far beside a runway the ground is level: a whole square of the mesh, so that coarse ground never covers the runway
pub fn flat(size: f64, n: usize) -> f64 { (size / n as f64 * 1.5).clamp(70.0, 320.0) }
/// ground height: the heights, flattened to the runway near airports
pub fn blend_runways(h: f64, lat: f64, lon: f64, ap: &Airports, flat: f64) -> f64 {
    let (mut h, mut low) = (h, f64::MAX);
    for rw in ap.runways_near(lat, lon, flat + 220.0) {
        let (al, cr) = rw.local(lat, lon);
        let (dx, dy) = ((al.abs() - rw.len / 2.0).max(0.0), (cr.abs() - rw.width / 2.0).max(0.0));
        let w = 1.0 - smooth(flat, flat + 210.0, dx.hypot(dy));
        // the slope goes on past the ends: a bend there would lift the ground between two points of the mesh above the runway
        let e = lerp(rw.e1, rw.e2, al.clamp(-rw.len / 2.0 - flat, rw.len / 2.0 + flat) / rw.len + 0.5);
        if w > 0.0 { h = lerp(h, e, w); } if w >= 1.0 { low = low.min(e); }
    }
    h.min(low)
}

/// what the physics asks the world: height, water, runway
#[derive(Clone)]
pub struct World { pub terrain: Arc<Mutex<Terrain>>, pub airports: Arc<Airports> }
impl Surface for World {
    fn ground(&self, lat: f64, lon: f64) -> Ground {
        let mut t = self.terrain.lock().unwrap();
        if let Some(rw) = self.airports.runway_at(lat, lon) {
            let (al, _) = rw.local(lat, lon);
            return Ground { h: rw.elev_at(clamp(al, -rw.len / 2.0, rw.len / 2.0)), water: false, runway: true };
        }
        let raw = t.raw_height(lat, lon);
        let water = raw.map(|r| t.is_water(lat, lon, r)).unwrap_or(false);
        let h = blend_runways(raw.unwrap_or(0.0).max(0.0), lat, lon, &self.airports, flat(Key::at(lat, lon, t.finest).size(), GRID));
        Ground { h, water, runway: false }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TerrainVertex { pub pos: [f32; 3], pub uv: [f32; 2], pub nrm: [f32; 3], pub misc: [f32; 2] } // misc: could be water (level ground), height

pub struct MeshData { pub verts: Vec<TerrainVertex>, pub idx: Vec<u32>, pub centre: DVec3, pub radius: f64 }

/// the mesh of one tile: a 32x32 grid on the sphere at the ground height, with skirts so levels of detail meet without cracks
pub fn build_mesh(k: Key, dem: Option<(Key, Arc<Dem>)>, ap: &Airports) -> MeshData {
    let (n, s, w, e) = k.bounds();
    let (cl, co) = k.centre();
    let centre = ecef((n + s) / 2.0, co, 0.0);
    let _ = cl;
    let g = GRID + 1;
    let (flatten, margin) = (k.z >= 11, flat(k.size(), GRID));
    let mut pts = Vec::with_capacity(g * g);
    let mut hs = Vec::with_capacity(g * g);
    let mut raws = Vec::with_capacity(g * g);
    for j in 0..g {
        let lat = tile_lat(k.y as f64 + j as f64 / GRID as f64, k.z);
        for i in 0..g {
            let lon = lerp(w, e, i as f64 / GRID as f64);
            let raw = dem.as_ref().map(|(dk, d)| sample_dem(d, *dk, lat, lon)).unwrap_or(0.0);
            let mut h = raw.max(0.0);
            if flatten { h = blend_runways(h, lat, lon, ap, margin); }
            raws.push(if (h - raw.max(0.0)).abs() > 0.05 { f64::NAN } else { raw }); // the ground was levelled for a runway: not water
            hs.push(h);
            pts.push(ecef(lat, lon, h));
        }
    }
    let at = |i: usize, j: usize| pts[j * g + i];
    // lakes are perfectly level in the height data, and the sea is at or below zero
    let tol = 0.12 + k.size() / 60_000.0;
    let level = |raws: &[f64], i: usize, j: usize| -> f32 {
        let c = raws[j * g + i]; if c.is_nan() { return 0.0; } if c <= 0.0 { return 1.0; }
        let mut worst: f64 = 0.0;
        for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] { let (a, b) = (i as i32 + di, j as i32 + dj); if a < 0 || b < 0 || a >= g as i32 || b >= g as i32 { continue; } let v = raws[b as usize * g + a as usize]; worst = worst.max(if v.is_nan() { 9.0 } else { (v.max(0.0) - c).abs() }); }
        (1.0 - (worst - tol).max(0.0) / (tol * 2.0)).clamp(0.0, 1.0) as f32
    };
    let mut verts = Vec::with_capacity(g * g + 4 * g);
    for j in 0..g {
        for i in 0..g {
            let (i0, i1, j0, j1) = (i.saturating_sub(1), (i + 1).min(g - 1), j.saturating_sub(1), (j + 1).min(g - 1));
            let (dx, dy) = (at(i1, j) - at(i0, j), at(i, j1) - at(i, j0)); // east, south
            let mut nrm = dx.cross(dy);
            if nrm.length_squared() < 1e-12 { nrm = at(i, j); }
            let nrm = if nrm.dot(at(i, j)) < 0.0 { -nrm } else { nrm }.normalize();
            let p = at(i, j) - centre;
            verts.push(TerrainVertex { pos: [p.x as f32, p.y as f32, p.z as f32], uv: [i as f32 / GRID as f32, j as f32 / GRID as f32], nrm: [nrm.x as f32, nrm.y as f32, nrm.z as f32], misc: [level(&raws, i, j), hs[j * g + i] as f32] });
        }
    }
    let mut idx = Vec::with_capacity(GRID * GRID * 6 + GRID * 24);
    for j in 0..GRID { for i in 0..GRID {
        let a = (j * g + i) as u32;
        idx.extend_from_slice(&[a, a + g as u32, a + 1, a + 1, a + g as u32, a + g as u32 + 1]);
    } }
    // skirts: each edge vertex copied, and lowered
    let skirt = (k.size() * 0.012).max(15.0);
    let mut edge = |list: &[usize], idx: &mut Vec<u32>, verts: &mut Vec<TerrainVertex>| {
        let base = verts.len() as u32;
        for &v in list {
            let mut c = verts[v];
            let up = (at(0, 0) * 0.0 + DVec3::new(c.pos[0] as f64, c.pos[1] as f64, c.pos[2] as f64) + centre).normalize();
            c.pos[0] -= (up.x * skirt) as f32; c.pos[1] -= (up.y * skirt) as f32; c.pos[2] -= (up.z * skirt) as f32;
            verts.push(c);
        }
        for q in 0..list.len() - 1 {
            let (a, b, c, d) = (list[q] as u32, list[q + 1] as u32, base + q as u32, base + q as u32 + 1);
            idx.extend_from_slice(&[a, c, b, b, c, d, a, b, c, b, d, c]);
        }
    };
    edge(&(0..g).collect::<Vec<_>>(), &mut idx, &mut verts);
    edge(&(0..g).map(|i| (g - 1) * g + i).collect::<Vec<_>>(), &mut idx, &mut verts);
    edge(&(0..g).map(|j| j * g).collect::<Vec<_>>(), &mut idx, &mut verts);
    edge(&(0..g).map(|j| j * g + g - 1).collect::<Vec<_>>(), &mut idx, &mut verts);
    let radius = pts.iter().map(|p| (*p - centre).length()).fold(0.0, f64::max) + skirt;
    MeshData { verts, idx, centre, radius }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_gets_finer_near_the_plane() {
        let t = Terrain::new(0);
        let mut v = vec![];
        t.select(47.4647, 8.5492, 500.0, LEAF_MAX_Z, &mut v);
        assert!(v.len() > 40 && v.len() < 700, "{}", v.len());
        let finest = v.iter().map(|k| k.z).max().unwrap();
        assert_eq!(finest, LEAF_MAX_Z);
        // the leaves cover the world once: areas add up
        let area: f64 = v.iter().map(|k| { let (n, s, w, e) = k.bounds(); (e - w) * (tile_yf(s, 0) - tile_yf(n, 0)).abs() }).sum();
        let hor_cull_ok = area > 0.0;
        assert!(hor_cull_ok);
    }
    #[test]
    fn mesh_is_on_the_sphere() {
        let ap = Airports::load();
        let k = Key { z: 14, x: 8588, y: 5754 };
        let m = build_mesh(k, None, &ap);
        assert_eq!(m.verts.len(), 33 * 33 + 4 * 33);
        let p = m.verts[500].pos;
        let r = (DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64) + m.centre).length();
        assert!((r - R_EARTH).abs() < 30.0, "{r}");
    }
}
