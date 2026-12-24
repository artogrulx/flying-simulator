//! Airports (OurAirports, public domain): the list that ships with the game, searched by name and by place.
use crate::geo::*;
use std::collections::HashMap;

pub struct Runway {
    pub id1: String, pub id2: String,
    pub lat1: f64, pub lon1: f64, pub lat2: f64, pub lon2: f64,
    pub width: f64, pub e1: f64, pub e2: f64, pub len: f64, pub hdg1: f64,
    pub clat: f64, pub clon: f64, pub elev: f64,
    cos_lat: f64, sin_h: f64, cos_h: f64,
}
impl Runway {
    /// metres along the runway (from the centre toward end 2) and across it (right of the end-1 direction)
    pub fn local(&self, lat: f64, lon: f64) -> (f64, f64) {
        let dx = (lon - self.clon) * M_PER_DEG * self.cos_lat;
        let dy = (lat - self.clat) * M_PER_DEG;
        (dx * self.sin_h + dy * self.cos_h, dx * self.cos_h - dy * self.sin_h)
    }
    pub fn point_at(&self, along: f64, cross: f64) -> (f64, f64) {
        let dy = along * self.cos_h - cross * self.sin_h;
        let dx = along * self.sin_h + cross * self.cos_h;
        (self.clat + dy / M_PER_DEG, self.clon + dx / (M_PER_DEG * self.cos_lat))
    }
    pub fn elev_at(&self, along: f64) -> f64 { lerp(self.e1, self.e2, clamp(along / self.len + 0.5, 0.0, 1.0)) }
}

pub struct Airport {
    pub ident: String, pub name: String, pub city: String, pub cc: String,
    pub lat: f64, pub lon: f64, pub elev: f64, pub large: bool, pub runways: Vec<Runway>, key: String,
}

pub struct Airports { pub list: Vec<Airport>, cells: HashMap<(i32, i32), Vec<usize>> }

const DATA: &str = include_str!("../../src/airports.txt");

fn fold(s: &str) -> String {
    s.chars().map(|c| match c {
        'à'..='å' | 'À'..='Å' => 'a', 'ç' | 'Ç' => 'c', 'è'..='ë' | 'È'..='Ë' => 'e', 'ì'..='ï' | 'Ì'..='Ï' => 'i', 'ñ' | 'Ñ' => 'n',
        'ò'..='ö' | 'Ò'..='Ö' | 'ø' | 'Ø' => 'o', 'ù'..='ü' | 'Ù'..='Ü' => 'u', 'ý' | 'ÿ' => 'y', c => c.to_ascii_lowercase(),
    }).collect()
}

impl Airports {
    pub fn load() -> Airports {
        let mut list = Vec::new();
        for line in DATA.lines() {
            let f: Vec<&str> = line.split(';').collect();
            if f.len() < 9 { continue; }
            let num = |s: &str| s.parse::<f64>().unwrap_or(0.0);
            let elev_ap = if f[6].is_empty() { 0.0 } else { num(f[6]) / FT };
            let mut runways = Vec::new();
            for r in f[8].split('|') {
                let g: Vec<&str> = r.split(',').collect();
                if g.len() < 10 { continue; }
                let (lat1, lon1) = (num(g[2]), num(g[3]));
                let (lat2, lon2) = (lat1 + num(g[4]) / 1e5, lon1 + num(g[5]) / 1e5);
                let e1 = if g[7].is_empty() { elev_ap } else { num(g[7]) / FT };
                let e2 = if g[8].is_empty() { e1 } else { num(g[8]) / FT };
                let len = dist(lat1, lon1, lat2, lon2);
                if len <= 300.0 { continue; }
                let hdg1 = bearing(lat1, lon1, lat2, lon2);
                let (clat, clon) = ((lat1 + lat2) / 2.0, (lon1 + lon2) / 2.0);
                let w = num(g[6]);
                runways.push(Runway {
                    id1: g[0].to_string(), id2: g[1].to_string(), lat1, lon1, lat2, lon2,
                    width: ((if w > 0.0 { w } else { 100.0 }) / FT).max(18.0), e1, e2, len, hdg1, clat, clon, elev: (e1 + e2) / 2.0,
                    cos_lat: (clat * DEG).cos(), sin_h: (hdg1 * DEG).sin(), cos_h: (hdg1 * DEG).cos(),
                });
            }
            if runways.is_empty() { continue; }
            let elev = runways[0].elev;
            let key = fold(&format!("{} {} {} {}", f[0], f[1], f[2], f[3]));
            list.push(Airport { ident: f[0].into(), name: f[1].into(), city: f[2].into(), cc: f[3].into(), lat: num(f[4]), lon: num(f[5]), elev, large: f[7] == "L", runways, key });
        }
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, a) in list.iter().enumerate() { cells.entry((a.lat.floor() as i32, a.lon.floor() as i32)).or_default().push(i); }
        Airports { list, cells }
    }
    pub fn by_ident(&self, ident: &str) -> Option<&Airport> { self.list.iter().find(|a| a.ident.eq_ignore_ascii_case(ident)) }
    pub fn search(&self, q: &str, limit: usize) -> Vec<&Airport> {
        let q = fold(q.trim());
        if q.is_empty() { return vec![]; }
        let words: Vec<&str> = q.split_whitespace().collect();
        let mut hits: Vec<(i32, &Airport)> = self.list.iter().filter(|a| words.iter().all(|w| a.key.contains(w))).map(|a| {
            let mut s = if a.large { 2 } else { 0 };
            if a.ident.eq_ignore_ascii_case(&q) { s += 10; }
            if fold(&a.city).starts_with(&q) || fold(&a.name).starts_with(&q) { s += 3; }
            (s, a)
        }).collect();
        hits.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.name.len().cmp(&y.1.name.len())));
        hits.into_iter().take(limit).map(|h| h.1).collect()
    }
    /// every runway within `radius` metres
    pub fn runways_near(&self, lat: f64, lon: f64, radius: f64) -> Vec<&Runway> {
        let d_lat = (radius / M_PER_DEG).ceil() as i32;
        let d_lon = ((radius / (M_PER_DEG * (lat * DEG).cos().max(0.05))).ceil() as i32).min(180);
        let (la0, lo0) = (lat.floor() as i32, lon.floor() as i32);
        let mut out = Vec::new();
        for a in (la0 - d_lat)..=(la0 + d_lat) {
            for o in (lo0 - d_lon)..=(lo0 + d_lon) {
                let o = ((o + 180).rem_euclid(360)) - 180;
                if let Some(c) = self.cells.get(&(a, o)) {
                    for &i in c { let ap = &self.list[i]; if dist(lat, lon, ap.lat, ap.lon) < radius { out.extend(ap.runways.iter()); } }
                }
            }
        }
        out
    }
    /// the runway (if any) under this point, for the ground height and the wheels' friction
    pub fn runway_at(&self, lat: f64, lon: f64) -> Option<&Runway> {
        for rw in self.runways_near(lat, lon, 4000.0) {
            let (along, cross) = rw.local(lat, lon);
            if along.abs() <= rw.len / 2.0 + 20.0 && cross.abs() <= rw.width / 2.0 + 25.0 { return Some(rw); }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_zurich() {
        let a = Airports::load();
        assert!(a.list.len() > 3000, "{}", a.list.len());
        let z = a.by_ident("LSZH").expect("LSZH");
        assert!(z.runways.len() >= 3 && z.runways[0].len > 2000.0);
        assert!(a.search("zurich", 5).iter().any(|x| x.ident == "LSZH"));
        let rw = &z.runways[0];
        assert!(a.runway_at(rw.clat, rw.clon).is_some());
    }
}
