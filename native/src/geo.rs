//! Earth, local frames and map tiles. The ground is a sphere (as in the web version), and the world is
//! simulated in a flat local frame (x east, y up, z south; the nose of a plane points to -z) that is moved along
//! as the plane flies.
use glam::{DMat3, DQuat, DVec3};
use std::f64::consts::PI;

pub const R_EARTH: f64 = 6_371_008.8;
pub const DEG: f64 = PI / 180.0;
pub const RAD: f64 = 180.0 / PI;
pub const G: f64 = 9.80665;
pub const KT: f64 = 1.943844; // m/s to knots
pub const FT: f64 = 3.28084; // metres to feet
pub const FPM: f64 = 196.8504; // m/s to feet per minute
pub const M_PER_DEG: f64 = PI * R_EARTH / 180.0;

pub fn clamp(x: f64, a: f64, b: f64) -> f64 { x.max(a).min(b) }
pub fn lerp(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
pub fn smooth(a: f64, b: f64, x: f64) -> f64 { let t = clamp((x - a) / (b - a), 0.0, 1.0); t * t * (3.0 - 2.0 * t) }
pub fn wrap360(d: f64) -> f64 { ((d % 360.0) + 360.0) % 360.0 }
pub fn wrap180(d: f64) -> f64 { let d = wrap360(d); if d > 180.0 { d - 360.0 } else { d } }

/// the web version's hash of two whole numbers, 0..1 (the daily challenge depends on it being the same)
pub fn hash2(x: i32, y: i32) -> f64 {
    let mut h = (x.wrapping_mul(374761393)) ^ (y.wrapping_mul(668265263));
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    (((h ^ ((h as u32) >> 16) as i32) as u32) as f64) / 4294967296.0
}
/// small deterministic value noise, used for turbulence and buffet
pub fn vnoise(x: f64, y: f64) -> f64 {
    let (xi, yi) = (x.floor(), y.floor());
    let (xf, yf) = (x - xi, y - yi);
    let (u, v) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let (xi, yi) = (xi as i32, yi as i32);
    lerp(lerp(hash2(xi, yi), hash2(xi + 1, yi), u), lerp(hash2(xi, yi + 1), hash2(xi + 1, yi + 1), u), v)
}

/// a point on the sphere, as a 3D position with z toward the north pole
pub fn ecef(lat: f64, lon: f64, h: f64) -> DVec3 {
    let (la, lo, r) = (lat * DEG, lon * DEG, R_EARTH + h);
    DVec3::new(r * la.cos() * lo.cos(), r * la.cos() * lo.sin(), r * la.sin())
}
pub fn from_ecef(p: DVec3) -> (f64, f64, f64) {
    let r = p.length();
    ((p.z / r).clamp(-1.0, 1.0).asin() * RAD, p.y.atan2(p.x) * RAD, r - R_EARTH)
}

pub fn dist(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1 * DEG, lat2 * DEG);
    let (dp, dl) = ((lat2 - lat1) * DEG, (lon2 - lon1) * DEG);
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * R_EARTH * a.sqrt().min(1.0).asin()
}
pub fn bearing(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2, dl) = (lat1 * DEG, lat2 * DEG, (lon2 - lon1) * DEG);
    wrap360((dl.sin() * p2.cos()).atan2(p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos()) * RAD)
}
pub fn dest(lat: f64, lon: f64, hdg: f64, d: f64) -> (f64, f64) {
    let (p1, l1, b, a) = (lat * DEG, lon * DEG, hdg * DEG, d / R_EARTH);
    let p2 = (p1.sin() * a.cos() + p1.cos() * a.sin() * b.cos()).asin();
    let l2 = l1 + (b.sin() * a.sin() * p1.cos()).atan2(a.cos() - p1.sin() * p2.sin());
    (p2 * RAD, wrap180(l2 * RAD))
}

/// The flat local frame: east, up and south axes at an origin on the sphere.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub lat: f64,
    pub lon: f64,
    pub origin: DVec3,
    pub east: DVec3,
    pub up: DVec3,
    pub south: DVec3,
}
impl Frame {
    pub fn new(lat: f64, lon: f64) -> Frame {
        let (la, lo) = (lat * DEG, lon * DEG);
        let east = DVec3::new(-lo.sin(), lo.cos(), 0.0);
        let up = DVec3::new(la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin());
        let north = DVec3::new(-la.sin() * lo.cos(), -la.sin() * lo.sin(), la.cos());
        Frame { lat, lon, origin: ecef(lat, lon, 0.0), east, up, south: -north }
    }
    pub fn to_local(&self, p: DVec3) -> DVec3 {
        let d = p - self.origin;
        DVec3::new(d.dot(self.east), d.dot(self.up), d.dot(self.south))
    }
    pub fn to_ecef(&self, l: DVec3) -> DVec3 { self.origin + self.east * l.x + self.up * l.y + self.south * l.z }
    pub fn from_geo(&self, lat: f64, lon: f64, h: f64) -> DVec3 { self.to_local(ecef(lat, lon, h)) }
    pub fn to_geo(&self, l: DVec3) -> (f64, f64, f64) { from_ecef(self.to_ecef(l)) }
    /// rotation that turns vectors of this frame into vectors of `other`
    pub fn rotation_to(&self, other: &Frame) -> DMat3 {
        let m = |v: DVec3| DVec3::new(v.dot(other.east), v.dot(other.up), v.dot(other.south));
        DMat3::from_cols(m(self.east), m(self.up), m(self.south))
    }
    /// rows of the matrix that takes an earth-fixed offset to local axes
    pub fn basis(&self) -> DMat3 { DMat3::from_cols(self.east, self.up, self.south).transpose() }
}

/// Orientation from a compass heading, pitch and bank in degrees (the nose points to -z at heading 0).
pub fn orient(hdg: f64, pitch: f64, bank: f64) -> DQuat {
    DQuat::from_euler(glam::EulerRot::YXZ, -hdg * DEG, pitch * DEG, -bank * DEG)
}

// ---- web map tiles (spherical mercator) ----
pub const MAX_LAT: f64 = 85.0511287798;
pub fn tile_xf(lon: f64, z: u8) -> f64 { (lon + 180.0) / 360.0 * (1u64 << z) as f64 }
pub fn tile_yf(lat: f64, z: u8) -> f64 {
    let la = lat.clamp(-MAX_LAT, MAX_LAT) * DEG;
    (1.0 - (la.tan() + 1.0 / la.cos()).ln() / PI) / 2.0 * (1u64 << z) as f64
}
pub fn tile_lon(x: f64, z: u8) -> f64 { x / (1u64 << z) as f64 * 360.0 - 180.0 }
pub fn tile_lat(y: f64, z: u8) -> f64 { let n = PI - 2.0 * PI * y / (1u64 << z) as f64; (0.5 * (n.exp() - (-n).exp())).atan() * RAD }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_round_trip() {
        let f = Frame::new(47.4647, 8.5492);
        let l = DVec3::new(1234.0, 567.0, -8901.0);
        let (la, lo, h) = f.to_geo(l);
        let back = f.from_geo(la, lo, h);
        assert!((back - l).length() < 1e-6, "{back:?}");
        assert!((f.from_geo(f.lat, f.lon, 100.0) - DVec3::new(0.0, 100.0, 0.0)).length() < 1e-6);
    }
    #[test]
    fn heading_points_the_right_way() {
        let q = orient(90.0, 0.0, 0.0); // east
        let nose = q * DVec3::new(0.0, 0.0, -1.0);
        assert!((nose - DVec3::new(1.0, 0.0, 0.0)).length() < 1e-9, "{nose:?}");
    }
    #[test]
    fn tiles() {
        assert!((tile_lon(tile_xf(8.5, 10), 10) - 8.5).abs() < 1e-9);
        assert!((tile_lat(tile_yf(47.4, 10), 10) - 47.4).abs() < 1e-9);
        assert!((dist(47.0, 8.0, 47.0, 9.0) - 75_900.0).abs() < 500.0);
    }
}
