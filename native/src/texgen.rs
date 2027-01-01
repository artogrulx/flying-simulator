//! The game's own textures, made by code when it starts: ground detail, metal, glass, bricks, roof tiles, leaves, balloon
//! cloth, clouds, glows, letters… One picture stack ("array") with a layer for each, so everything can be drawn with it bound.
use crate::draw2d::Canvas;

pub const SIZE: usize = 512;
pub const DETAIL: usize = 0; // red: soft patches, green: grass, blue: rock, alpha: ripples
pub const METAL: usize = 1;
pub const FACADE: usize = 2; // alpha: lit at night
pub const LEAF: usize = 3; // alpha: cut out
pub const NEEDLE: usize = 4;
pub const CLOTH: usize = 5;
pub const WICKER: usize = 6;
pub const WOOD: usize = 7;
pub const FABRIC: usize = 8;
pub const BRICK: usize = 9;
pub const TILES: usize = 10;
pub const HOUSE: usize = 11; // a wall with windows, alpha: lit
pub const CLOUD: usize = 12;
pub const GLOW: usize = 13;
pub const SMOKE: usize = 14;
pub const CONCRETE: usize = 15;
pub const OFFICE: usize = 16;
pub const LETTERS: usize = 17; // 8 x 5 cells
pub const FLAT: usize = 18; // plain white
pub const PANEL: usize = 19; // cockpit panel: leather grain and screws
pub const ROAD: usize = 20; // tarmac with a dashed line down the middle (v along the road)
pub const TAXI: usize = 21; // the same with a yellow line
pub const LAYERS: usize = 22;
/// what is in the cells of the LETTERS layer
pub const CHARS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-./ ";

fn hash(x: i32, y: i32, s: i32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393)) ^ (y.wrapping_mul(668_265_263)) ^ s.wrapping_mul(1_274_126_177);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f32 / 4_294_967_296.0
}
/// value noise that repeats every `p` cells across the picture
fn vn(u: f32, v: f32, p: i32, s: i32) -> f32 {
    let (x, y) = (u * p as f32, v * p as f32);
    let (xi, yi) = (x.floor(), y.floor());
    let (xf, yf) = (x - xi, y - yi);
    let (a, b) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let h = |i: i32, j: i32| hash((xi as i32 + i).rem_euclid(p), (yi as i32 + j).rem_euclid(p), s);
    let (t, w) = (h(0, 0) + (h(1, 0) - h(0, 0)) * a, h(0, 1) + (h(1, 1) - h(0, 1)) * a);
    t + (w - t) * b
}
fn fbm(u: f32, v: f32, p: i32, oct: i32, s: i32) -> f32 {
    let (mut t, mut a, mut n, mut q) = (0.0, 0.5, 0.0, p);
    for o in 0..oct { t += vn(u, v, q, s + o) * a; n += a; a *= 0.5; q *= 2; }
    t / n
}
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }

/// the cells of a brick-like pattern: cell number, and how far inside the cell (0..1 each way)
fn bricks(u: f32, v: f32, nx: i32, ny: i32) -> (i32, i32, f32, f32) {
    let y = v * ny as f32; let r = y.floor() as i32;
    let x = u * nx as f32 + if r % 2 == 0 { 0.0 } else { 0.5 }; let c = x.floor() as i32;
    (c.rem_euclid(nx), r, x - x.floor(), y - y.floor())
}
/// a grid of windows: 1 inside the glass, and the cell
fn windows(u: f32, v: f32, nx: i32, ny: i32, b: [f32; 4]) -> (f32, i32, i32, f32, f32) {
    let (x, y) = (u * nx as f32, v * ny as f32);
    let (cx, cy, fx, fy) = (x.floor() as i32, y.floor() as i32, x - x.floor(), y - y.floor());
    let e = 0.012 * nx as f32;
    let m = ss(b[0] - e, b[0] + e, fx) * (1.0 - ss(b[2] - e, b[2] + e, fx)) * ss(b[1] - e, b[1] + e, fy) * (1.0 - ss(b[3] - e, b[3] + e, fy));
    (m, cx, cy, fx, fy)
}

fn texel(layer: usize, u: f32, v: f32) -> [f32; 4] {
    let gray = |g: f32, a: f32| [g, g, g, a];
    let c3 = |c: [f32; 3], a: f32| [c[0], c[1], c[2], a];
    match layer {
        DETAIL => {
            let soft = fbm(u, v, 4, 5, 1);
            let grass = vn(u, v, 128, 11) * 0.45 + vn(u, v, 64, 12) * 0.3 + vn(u + fbm(u, v, 8, 2, 13) * 0.03, v, 200, 14) * 0.25;
            let r = fbm(u, v, 6, 6, 21); let ridge = 1.0 - (r * 2.0 - 1.0).abs() * 2.4;
            let ripple = fbm(u + 0.02 * vn(u, v, 6, 31), v, 10, 5, 32);
            [soft, grass, ridge.clamp(0.0, 1.0) * 0.6 + r * 0.4, ripple]
        }
        METAL => { // corrugated sheet with rows of screws, and rust and rain streaks
            let w = (u * 32.0 * std::f32::consts::TAU).sin();
            let (sx, sy) = ((u * 8.0).fract() - 0.5, (v * 4.0).fract() - 0.5);
            let screw = 1.0 - ss(0.018, 0.03, (sx * 0.5).hypot(sy));
            let seam = 1.0 - ss(0.004, 0.01, ((v * 2.0).fract() - 0.5).abs() / 2.0);
            let streak = fbm(u, v * 0.12, 40, 3, 41);
            let g = 0.78 + w * 0.13 - seam * 0.25 - screw * 0.35 - (streak - 0.5).max(0.0) * 0.5;
            let rust = ss(0.62, 0.8, fbm(u, v * 0.4, 12, 4, 45)) * 0.45;
            c3(mix([g, g, g * 1.01], [g * 0.72, g * 0.5, g * 0.36], rust), 1.0)
        }
        FACADE => { // a glass front with steel frames
            let (m, cx, cy, fx, fy) = windows(u, v, 8, 4, [0.05, 0.05, 0.95, 0.95]);
            let r = hash(cx, cy, 51);
            let sky = mix([0.10, 0.16, 0.22], [0.42, 0.56, 0.68], (1.0 - fy) * 0.55 + r * 0.25 + 0.2 * ss(0.0, 0.1, fx - fy * 0.6 - 0.1) * (1.0 - ss(0.2, 0.3, fx - fy * 0.6 - 0.1)));
            let frame = 0.62 + 0.08 * vn(u, v, 64, 52);
            c3(mix([frame, frame, frame * 1.02], sky, m), m * if r > 0.28 { 0.55 + 0.45 * hash(cx, cy, 53) } else { 0.0 })
        }
        LEAF => { // clumps of leaves
            let mut best = [0.0f32; 4];
            let n = 9;
            for j in -1..=1 { for i in -1..=1 {
                let (cx, cy) = ((u * n as f32).floor() as i32 + i, (v * n as f32).floor() as i32 + j);
                for k in 0..3 {
                    let (hx, hy) = (cx.rem_euclid(n), cy.rem_euclid(n));
                    let (px, py) = (cx as f32 + hash(hx, hy, 61 + k), cy as f32 + hash(hx, hy, 71 + k));
                    let a = hash(hx, hy, 81 + k) * 6.283;
                    let (dx, dy) = (u * n as f32 - px, v * n as f32 - py);
                    let (x, y) = (dx * a.cos() + dy * a.sin(), -dx * a.sin() + dy * a.cos());
                    let d = (x / 0.62).powi(2) + (y / 0.3).powi(2);
                    if d < 1.0 { let z = hash(hx, hy, 91 + k); if z > best[3] { let g = 0.5 + 0.5 * z - 0.12 * (1.0 - ss(0.0, 0.05, y.abs())); best = [g * 0.92, g, g * 0.82, z.max(0.02)]; } }
                }
            } }
            if best[3] > 0.0 { [best[0], best[1], best[2], 1.0] } else { [0.35, 0.4, 0.3, 0.0] }
        }
        NEEDLE => { // hanging branches, open between them near the bottom
            let row = v * 7.0; let r = row.floor() as i32; let f = row - row.floor();
            let x = u * 26.0 + hash(r, 0, 101) * 9.0; let c = x.floor() as i32; let fx = x - x.floor() - 0.5;
            let l = 0.55 + 0.45 * hash(c.rem_euclid(26), r, 102);
            let w = 0.5 * (1.0 - (f / l).min(1.0)).powf(0.7);
            let tone = 0.45 + 0.4 * (1.0 - f) + 0.2 * hash(c, r, 103) - 0.15 * ss(0.0, 0.5, fx.abs() * 2.0);
            [tone * 0.9, tone, tone * 0.85, if fx.abs() < w || f < 0.25 { 1.0 } else { 0.0 }]
        }
        CLOTH => { let s = 1.0 - ss(0.004, 0.014, ((u * 8.0).fract() - 0.5).abs() * 0.125); let t = 1.0 - ss(0.003, 0.01, ((v * 10.0).fract() - 0.5).abs() * 0.1); gray(0.9 - s * 0.28 - t * 0.12 + 0.07 * (fbm(u, v, 8, 4, 111) - 0.5) * 2.0 + 0.04 * ((u * 8.0).fract() * 6.283).cos(), 1.0) }
        WICKER => { let (x, y) = (u * 32.0, v * 48.0); let over = ((x.floor() as i32 + y.floor() as i32) % 2) as f32; let h = (y.fract() * std::f32::consts::PI).sin() * (0.65 + 0.35 * (x.fract() * std::f32::consts::PI).sin()); let g = (0.42 + 0.45 * h) * (0.75 + 0.25 * over) * (0.85 + 0.3 * hash(x as i32, y as i32, 121)); [g, g * 0.72, g * 0.42, 1.0] }
        WOOD => { // planks with nails, and a frame round the edge
            let p = u * 5.0; let i = p.floor() as i32; let f = p - p.floor();
            let grain = fbm(u * 1.0 + 0.01 * fbm(u, v, 4, 3, 133), v * 0.06, 48, 4, 131 + i);
            let mut g = 0.62 + 0.4 * (grain - 0.5) + 0.12 * (hash(i, 0, 132) - 0.5) - 0.5 * (1.0 - ss(0.0, 0.03, f.min(1.0 - f)));
            let e = u.min(1.0 - u).min(v.min(1.0 - v));
            if e < 0.09 { g = g * 0.55 + 0.36 - 0.35 * ss(0.082, 0.09, e); }
            [g, g * 0.76, g * 0.5, 1.0]
        }
        FABRIC => { let w = ((u * 128.0 * 6.283).sin() * (v * 128.0 * 6.283).sin()) * 0.035; let f = fbm(u, v, 5, 4, 141); gray(0.86 + w + (f - 0.5) * 0.22, 1.0) }
        BRICK => { let (c, r, fx, fy) = bricks(u, v, 16, 40); let m = ss(0.0, 0.05, fx.min(1.0 - fx)) * ss(0.0, 0.12, fy.min(1.0 - fy)); let t = hash(c, r, 151); let n = fbm(u, v, 64, 3, 152); let b = mix([0.62, 0.32, 0.22], [0.78, 0.47, 0.34], t); c3(mix([0.74, 0.71, 0.66], [b[0] * (0.8 + 0.4 * n), b[1] * (0.8 + 0.4 * n), b[2] * (0.8 + 0.4 * n)], m), 1.0) }
        TILES => { let (c, r, fx, fy) = bricks(u, v, 20, 16); let round = (fx * std::f32::consts::PI).sin(); let t = hash(c, r, 161); let g = (0.55 + 0.35 * round) * (0.62 + 0.38 * ss(0.0, 0.25, fy)) * (0.8 + 0.35 * t) * (0.85 + 0.3 * fbm(u, v, 24, 3, 162)); gray(g, 1.0) }
        HOUSE => { // plaster, windows with frames and sills
            let (m, cx, cy, fx, fy) = windows(u, v, 4, 4, [0.3, 0.22, 0.7, 0.74]);
            let (o, ..) = windows(u, v, 4, 4, [0.26, 0.18, 0.74, 0.8]);
            let bar = 1.0 - ss(0.008, 0.016, (fx - 0.5).abs().min((fy - 0.45).abs()));
            let r = hash(cx, cy, 171);
            let wall = 0.88 + 0.16 * (fbm(u, v, 32, 4, 172) - 0.5) - 0.14 * ss(0.8, 0.95, fy) * vn(u, v * 0.2, 60, 173);
            let mut c = [wall, wall * 0.985, wall * 0.95];
            c = mix(c, [0.93, 0.93, 0.91], o); c = mix(c, mix([0.07, 0.09, 0.12], [0.35, 0.43, 0.5], (1.0 - fy) * 0.6 + 0.3 * r), m * (1.0 - bar));
            if fy > 0.8 && fy < 0.84 && fx > 0.23 && fx < 0.77 { c = [0.6, 0.59, 0.56]; }
            c3(c, m * (1.0 - bar) * if r > 0.45 { 0.6 + 0.4 * r } else { 0.0 })
        }
        CLOUD => { let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0); let r = x.hypot(y); let n = fbm(u, v, 4, 6, 181) * 0.7 + fbm(u, v, 9, 4, 184) * 0.3; let d = 1.0 - r - (0.62 - n) * 0.95; let a = ss(0.0, 0.42, d) * (1.0 - ss(0.86, 1.0, r)); gray(0.82 + 0.36 * (n - 0.4), a) }
        GLOW => { let r = (u * 2.0 - 1.0).hypot(v * 2.0 - 1.0); let core = 1.0 - ss(0.0, 0.18, r); let halo = (1.0 - r).max(0.0).powi(3); gray(1.0, (core + halo * 0.6).min(1.0)) }
        SMOKE => { let r = (u * 2.0 - 1.0).hypot(v * 2.0 - 1.0); let n = fbm(u, v, 5, 5, 191); gray(0.78 + 0.4 * (n - 0.45), ss(0.0, 0.7, 1.0 - r - (0.55 - n) * 0.7) * (1.0 - ss(0.8, 1.0, r))) }
        CONCRETE => { let (fx, fy) = ((u * 4.0).fract(), (v * 4.0).fract()); let j = 1.0 - ss(0.0, 0.012, fx.min(1.0 - fx).min(fy.min(1.0 - fy))); let t = hash((u * 4.0) as i32, (v * 4.0) as i32, 201); let n = fbm(u, v, 24, 5, 202); let g = 0.66 + 0.24 * (n - 0.5) + 0.07 * (t - 0.5) - 0.3 * j; let crack = 1.0 - ss(0.0, 0.012, (fbm(u, v, 5, 5, 203) - 0.5).abs()); gray(g - crack * 0.12, 1.0) }
        OFFICE => { // bands of tinted windows between panels
            let (m, cx, cy, _, fy) = windows(u, v, 8, 8, [0.06, 0.2, 0.94, 0.86]);
            let r = hash(cx, cy, 211); let pane = mix([0.08, 0.12, 0.17], [0.34, 0.44, 0.54], 0.5 * (1.0 - fy) + 0.4 * r);
            let p = 0.74 + 0.1 * (fbm(u, v, 40, 3, 212) - 0.5) - 0.08 * ss(0.9, 1.0, fy);
            c3(mix([p, p, p * 0.99], pane, m), m * if r > 0.5 { 0.5 + 0.5 * r } else { 0.0 })
        }
        PANEL => { let n = vn(u, v, 200, 221) * 0.5 + vn(u, v, 90, 222) * 0.5; let (sx, sy) = ((u * 6.0).fract() - 0.5, (v * 6.0).fract() - 0.5); let screw = 1.0 - ss(0.03, 0.05, sx.hypot(sy)); gray(0.82 + 0.3 * (n - 0.5) - 0.3 * screw, 1.0) }
        TAXI => { let n = fbm(u, v, 32, 4, 231); let e = u.min(1.0 - u); let l = (1.0 - ss(0.006, 0.012, (u - 0.5).abs())).max(1.0 - ss(0.005, 0.010, (e - 0.03).abs())) * 0.9; let g = 0.34 + 0.16 * (n - 0.5) - 0.03 * (1.0 - ss(0.0, 0.01, (v * 2.0).fract().min(1.0 - (v * 2.0).fract()))); [g + (0.93 - g) * l, g + (0.70 - g) * l, g + (0.10 - g) * l, 1.0] }
        ROAD => { let n = fbm(u, v, 32, 4, 231); let e = u.min(1.0 - u); let line = (1.0 - ss(0.012, 0.024, (u - 0.5).abs())) * ss(0.48, 0.5, v) + (1.0 - ss(0.010, 0.020, (e - 0.06).abs())); let g = 0.27 + 0.16 * (n - 0.5) - 0.06 * (1.0 - ss(0.05, 0.12, ((u - 0.27).abs()).min((u - 0.73).abs()))); let k = line.min(1.0) * 0.85; gray(g + (0.86 - g) * k, 1.0) }
        _ => [1.0; 4],
    }
}

fn letters() -> Vec<u8> {
    let mut c = Canvas::new(SIZE, SIZE, [1.0; 3], 0.0);
    let (cw, ch) = (SIZE as f32 / 8.0, SIZE as f32 / 5.0);
    for (i, l) in CHARS.chars().enumerate() {
        let (x0, y0) = ((i % 8) as f32 * cw, (i / 8) as f32 * ch);
        let s = l.to_string(); let (_, w) = crate::draw2d::outline(&s, false);
        // each letter fills its cell: narrow and tall, the way they are painted on runways
        let (kx, ky) = ((cw - 14.0) / w.max(0.55), ch - 22.0);
        c.text(&s, 0.045, [1.0; 3], 1.0, &|x, y| [x0 + cw / 2.0 + (x - w / 2.0) * kx, y0 + ch - 11.0 - y * ky]);
    }
    c.bytes()
}

fn half(p: &[u8], s: usize, cut: bool) -> Vec<u8> {
    let n = s / 2; let mut q = vec![0u8; n * n * 4];
    for y in 0..n { for x in 0..n { for c in 0..4 {
        let i = |xx: usize, yy: usize| p[(yy * s + xx) * 4 + c] as u32;
        let mut v = (i(2 * x, 2 * y) + i(2 * x + 1, 2 * y) + i(2 * x, 2 * y + 1) + i(2 * x + 1, 2 * y + 1) + 2) / 4;
        if cut && c == 3 { v = (v * 23 / 20).min(255); } // leaves must not vanish with distance
        q[(y * n + x) * 4 + c] = v as u8;
    } } }
    q
}
/// halved copies down to one pixel, for drawing far away
pub fn mips(full: Vec<u8>, size: usize, cut: bool) -> Vec<Vec<u8>> { let mut m = vec![full]; let mut s = size; while s > 1 { let q = half(m.last().unwrap(), s, cut); m.push(q); s /= 2; } m }

/// every layer with its smaller copies (made on several threads)
pub fn all() -> Vec<Vec<Vec<u8>>> {
    let mut out: Vec<Vec<Vec<u8>>> = vec![];
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..LAYERS).map(|l| sc.spawn(move || {
            let px = if l == LETTERS { letters() } else {
                let mut v = Vec::with_capacity(SIZE * SIZE * 4);
                for y in 0..SIZE { for x in 0..SIZE { for c in texel(l, (x as f32 + 0.5) / SIZE as f32, (y as f32 + 0.5) / SIZE as f32) { v.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8); } } }
                v
            };
            mips(px, SIZE, l == LEAF || l == NEEDLE)
        })).collect();
        for h in hs { out.push(h.join().expect("texture")); }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn textures_repeat_and_have_detail() {
        for l in [DETAIL, METAL, BRICK, TILES, CONCRETE, OFFICE, HOUSE, FACADE, LEAF] {
            let mut seam = 0.0f32; let (mut lo, mut hi) = (1.0f32, 0.0f32);
            for i in 0..64 { let t = i as f32 / 64.0; let (a, b) = (texel(l, 0.0002, t), texel(l, 0.9998, t)); seam += (a[1] - b[1]).abs() / 64.0; let m = texel(l, t, 0.37)[1]; lo = lo.min(m); hi = hi.max(m); }
            assert!(seam < 0.12, "layer {l} seam {seam}"); assert!(hi - lo > 0.05, "layer {l} is flat: {lo} {hi}");
        }
    }
    #[test]
    fn letter_sheet() { let l = letters(); let ink = |i: usize| { let mut n = 0; for y in 0..SIZE / 5 { for x in 0..SIZE / 8 { if l[(((i / 8) * SIZE / 5 + y) * SIZE + (i % 8) * SIZE / 8 + x) * 4 + 3] > 128 { n += 1; } } } n }; assert!(ink(1) > 200 && ink(8) > 900 && ink(39) == 0, "{} {} {}", ink(1), ink(8), ink(39)); assert_eq!(CHARS.chars().count(), 40); }
    #[test]
    fn sizes() { let m = mips(vec![255; 16 * 16 * 4], 16, false); assert_eq!(m.len(), 5); assert_eq!(m[4], vec![255; 4]); }
}
