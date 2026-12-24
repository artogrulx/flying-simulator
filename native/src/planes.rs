//! The four aeroplanes: the numbers that make them fly (same as the web version) and the shapes of their bodies.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Engine { Prop, Jet }

#[derive(Clone, Debug, Default)]
pub struct ModelDef {
    pub len: f64, pub rad: f64, pub wing_y: f64, pub wing_z: f64, pub span: f64, pub cr: f64, pub ct: f64, pub sweep: f64,
    pub dihedral: f64, pub thick: f64, pub high: bool, pub tail_z: f64, pub hspan: f64, pub hcr: f64, pub hct: f64,
    pub fin: f64, pub fcr: f64, pub fct: f64, pub t_tail: bool, pub engine: &'static str, pub canopy: &'static str,
    pub colors: [&'static str; 3], pub wing_color: &'static str, pub winglet: f64, pub strut: bool, pub prop_r: f64, pub prop_n: u32,
}

#[derive(Clone, Debug)]
pub struct PlaneDef {
    pub id: &'static str, pub name: &'static str, pub kind: &'static str, pub desc: &'static str,
    pub engine: Engine, pub power: f64, pub static_thrust: f64, pub thrust: f64, pub rpm_idle: f64, pub rpm_max: f64,
    pub mass: f64, pub s: f64, pub b: f64, pub c: f64, pub inertia: [f64; 3],
    pub cl0: f64, pub cla: f64, pub clmax: f64, pub cd0: f64, pub e: f64, pub mcrit: f64,
    pub flaps: Vec<f64>, pub flap_names: Vec<&'static str>, pub flap_rate: f64, pub flap_cl: f64, pub flap_cd: f64, pub flap_cm: f64,
    pub gear_retract: bool, pub gear_cd: f64, pub spoiler_cd: f64, pub has_spoilers: bool, pub has_reverse: bool,
    pub cm0: f64, pub cma: f64, pub cmde: f64, pub cmq: f64, pub cmtrim: f64,
    pub clb: f64, pub clda: f64, pub clp: f64, pub clr: f64, pub cnb: f64, pub cndr: f64, pub cnr: f64, pub cnda: f64, pub cnp: f64, pub cyb: f64,
    pub vr: f64, pub vapp: f64, pub vy: f64, pub vcruise: f64, pub vne: f64, pub vs0: f64, pub vs1: f64, pub vfe: f64, pub vno: f64,
    pub ceiling: f64, pub g_limit: f64, pub vs_limit: f64,
    pub nose: [f64; 3], pub main: [f64; 3], pub wheel_r: f64, pub compress: f64, pub steer: f64, pub brake: f64,
    pub roll_rate: f64, pub eye: [f64; 3], pub len: f64, pub approach_flaps: usize, pub takeoff_flaps: usize, pub cruise_alt: f64,
    pub model: ModelDef,
}

impl PlaneDef {
    pub fn flap_max(&self) -> f64 { self.flaps.iter().cloned().fold(0.0, f64::max).max(1.0) }
}

fn base() -> PlaneDef {
    PlaneDef {
        id: "", name: "", kind: "", desc: "", engine: Engine::Prop, power: 0.0, static_thrust: 0.0, thrust: 0.0, rpm_idle: 0.0, rpm_max: 0.0,
        mass: 0.0, s: 0.0, b: 0.0, c: 0.0, inertia: [1.0; 3], cl0: 0.0, cla: 5.0, clmax: 1.4, cd0: 0.03, e: 0.8, mcrit: 0.8,
        flaps: vec![0.0], flap_names: vec!["UP"], flap_rate: 5.0, flap_cl: 0.0, flap_cd: 0.0, flap_cm: 0.0,
        gear_retract: false, gear_cd: 0.0, spoiler_cd: 0.0, has_spoilers: false, has_reverse: false,
        cm0: 0.0, cma: -1.0, cmde: 0.5, cmq: -15.0, cmtrim: 0.2,
        clb: 0.0, clda: 0.1, clp: -0.4, clr: 0.05, cnb: 0.08, cndr: 0.03, cnr: -0.12, cnda: 0.0, cnp: -0.02, cyb: -0.6,
        vr: 0.0, vapp: 0.0, vy: 0.0, vcruise: 0.0, vne: 0.0, vs0: 0.0, vs1: 0.0, vfe: 0.0, vno: 0.0, ceiling: 0.0, g_limit: 4.0, vs_limit: 4.0,
        nose: [0.0; 3], main: [0.0; 3], wheel_r: 0.3, compress: 0.1, steer: 30.0, brake: 0.5, roll_rate: 60.0, eye: [0.0; 3], len: 8.0,
        approach_flaps: 0, takeoff_flaps: 0, cruise_alt: 1000.0, model: ModelDef::default(),
    }
}

pub fn all() -> Vec<PlaneDef> {
    let trainer = PlaneDef {
        id: "trainer", name: "Sparrow T1", kind: "Trainer · one propeller", desc: "Easy and forgiving. Best for learning, sightseeing and landings.",
        engine: Engine::Prop, power: 100e3, static_thrust: 2600.0, rpm_idle: 750.0, rpm_max: 2700.0, mass: 1050.0, s: 16.2, b: 11.0, c: 1.5, inertia: [1825.0, 2667.0, 1285.0],
        cl0: 0.25, cla: 5.0, clmax: 1.5, cd0: 0.034, e: 0.75, mcrit: 0.6,
        flaps: vec![0.0, 10.0, 20.0, 30.0], flap_names: vec!["UP", "10°", "20°", "30°"], flap_rate: 6.0, flap_cl: 0.6, flap_cd: 0.055, flap_cm: 0.02,
        gear_cd: 0.012, cm0: 0.04, cma: -0.95, cmde: 0.5, cmq: -15.0, cmtrim: 0.22,
        clb: -0.12, clda: 0.095, clp: -0.5, clr: 0.06, cnb: 0.075, cndr: 0.028, cnr: -0.12, cnda: -0.006, cnp: -0.03, cyb: -0.6,
        vr: 55.0, vapp: 65.0, vy: 74.0, vcruise: 110.0, vne: 163.0, vs0: 42.0, vs1: 50.0, vfe: 85.0, vno: 129.0, ceiling: 4300.0, g_limit: 4.4, vs_limit: 4.8,
        nose: [0.0, -1.33, -1.55], main: [1.25, -1.33, 0.5], wheel_r: 0.27, compress: 0.1, steer: 30.0, brake: 0.55,
        roll_rate: 45.0, eye: [-0.28, 0.62, -0.55], len: 8.3, approach_flaps: 3, takeoff_flaps: 1, cruise_alt: 1500.0,
        model: ModelDef { len: 8.3, rad: 0.62, wing_y: 0.95, wing_z: -0.35, span: 11.0, cr: 1.6, ct: 1.15, sweep: 0.05, dihedral: 1.7, thick: 0.16, high: true,
            tail_z: 3.3, hspan: 3.4, hcr: 1.1, hct: 0.75, fin: 1.6, fcr: 1.4, fct: 0.85, engine: "nose", canopy: "cabin", strut: true,
            colors: ["#f4f5f7", "#c62828", "#1d3557"], wing_color: "", prop_r: 0.95, prop_n: 2, ..ModelDef::default() },
        ..base()
    };
    let aero = PlaneDef {
        id: "aero", name: "Kestrel X", kind: "Aerobatic · one propeller", desc: "Light, powerful and very quick to roll. Made for rings and races.",
        engine: Engine::Prop, power: 245e3, static_thrust: 5600.0, rpm_idle: 800.0, rpm_max: 2700.0, mass: 820.0, s: 11.6, b: 7.5, c: 1.6, inertia: [1300.0, 1900.0, 700.0],
        cl0: 0.05, cla: 5.0, clmax: 1.38, cd0: 0.026, e: 0.8, mcrit: 0.6,
        flaps: vec![0.0, 15.0], flap_names: vec!["UP", "DOWN"], flap_rate: 10.0, flap_cl: 0.35, flap_cd: 0.03, flap_cm: 0.0,
        gear_cd: 0.01, cm0: 0.0, cma: -0.55, cmde: 0.6, cmq: -10.0, cmtrim: 0.2,
        clb: -0.02, clda: 0.2, clp: -0.42, clr: 0.05, cnb: 0.085, cndr: 0.04, cnr: -0.11, cnda: -0.002, cnp: -0.02, cyb: -0.7,
        vr: 60.0, vapp: 75.0, vy: 95.0, vcruise: 160.0, vne: 220.0, vs0: 50.0, vs1: 55.0, vfe: 110.0, vno: 180.0, ceiling: 4800.0, g_limit: 10.0, vs_limit: 4.8,
        nose: [0.0, -1.18, -1.4], main: [1.05, -1.18, 0.38], wheel_r: 0.25, compress: 0.09, steer: 30.0, brake: 0.55,
        roll_rate: 360.0, eye: [0.0, 0.74, 0.2], len: 6.9, approach_flaps: 1, takeoff_flaps: 0, cruise_alt: 1200.0,
        model: ModelDef { len: 6.9, rad: 0.55, wing_y: -0.3, wing_z: -0.5, span: 7.5, cr: 1.95, ct: 1.15, sweep: 0.15, dihedral: 0.0, thick: 0.2, high: false,
            tail_z: 2.85, hspan: 3.0, hcr: 1.0, hct: 0.7, fin: 1.3, fcr: 1.3, fct: 0.8, engine: "nose", canopy: "bubble",
            colors: ["#ffd23f", "#e63946", "#14213d"], wing_color: "", prop_r: 0.95, prop_n: 3, ..ModelDef::default() },
        ..base()
    };
    let bizjet = PlaneDef {
        id: "bizjet", name: "Swift Jet", kind: "Business jet · two engines", desc: "Fast and high. Gear, spoilers, reverse thrust and an autopilot.",
        engine: Engine::Jet, thrust: 32e3, mass: 8200.0, s: 30.0, b: 15.6, c: 2.1, inertia: [60000.0, 92000.0, 34000.0],
        cl0: 0.15, cla: 5.2, clmax: 1.3, cd0: 0.022, e: 0.8, mcrit: 0.84,
        flaps: vec![0.0, 15.0, 30.0, 40.0], flap_names: vec!["UP", "15", "30", "40"], flap_rate: 4.0, flap_cl: 0.85, flap_cd: 0.06, flap_cm: -0.02,
        gear_retract: true, gear_cd: 0.018, spoiler_cd: 0.05, has_spoilers: true, has_reverse: true,
        cm0: 0.03, cma: -1.1, cmde: 0.62, cmq: -18.0, cmtrim: 0.2,
        clb: -0.07, clda: 0.1, clp: -0.45, clr: 0.08, cnb: 0.09, cndr: 0.035, cnr: -0.14, cnda: -0.004, cnp: -0.03, cyb: -0.7,
        vr: 110.0, vapp: 120.0, vy: 180.0, vcruise: 420.0, vne: 340.0, vs0: 92.0, vs1: 105.0, vfe: 200.0, vno: 300.0, ceiling: 13700.0, g_limit: 3.5, vs_limit: 4.0,
        nose: [0.0, -1.45, -5.6], main: [1.6, -1.45, 0.6], wheel_r: 0.33, compress: 0.12, steer: 35.0, brake: 0.5,
        roll_rate: 42.0, eye: [-0.45, 0.55, -5.0], len: 15.5, approach_flaps: 3, takeoff_flaps: 1, cruise_alt: 9000.0,
        model: ModelDef { len: 15.5, rad: 0.95, wing_y: -0.55, wing_z: 0.6, span: 15.6, cr: 3.0, ct: 1.2, sweep: 1.6, dihedral: 3.0, thick: 0.3, high: false,
            tail_z: 6.6, hspan: 5.6, hcr: 1.6, hct: 0.9, fin: 2.6, fcr: 2.6, fct: 1.6, t_tail: true, engine: "rear", canopy: "jet",
            colors: ["#f6f7f9", "#1b4f9c", "#0d2240"], wing_color: "#e9ecf0", winglet: 0.9, ..ModelDef::default() },
        ..base()
    };
    let liner = PlaneDef {
        id: "liner", name: "Albatross Liner", kind: "Airliner · two engines", desc: "A big passenger jet. Heavy and slow to turn: fly it smoothly.",
        engine: Engine::Jet, thrust: 240e3, mass: 64000.0, s: 122.6, b: 34.0, c: 4.2, inertia: [3.0e6, 4.2e6, 1.4e6],
        cl0: 0.2, cla: 5.5, clmax: 1.4, cd0: 0.021, e: 0.8, mcrit: 0.79,
        flaps: vec![0.0, 5.0, 10.0, 15.0, 25.0, 35.0], flap_names: vec!["UP", "1", "2", "3", "4", "FULL"], flap_rate: 2.5, flap_cl: 1.15, flap_cd: 0.07, flap_cm: -0.03,
        gear_retract: true, gear_cd: 0.016, spoiler_cd: 0.06, has_spoilers: true, has_reverse: true,
        cm0: 0.03, cma: -1.2, cmde: 0.68, cmq: -20.0, cmtrim: 0.22,
        clb: -0.08, clda: 0.085, clp: -0.45, clr: 0.08, cnb: 0.1, cndr: 0.04, cnr: -0.15, cnda: -0.004, cnp: -0.03, cyb: -0.75,
        vr: 140.0, vapp: 138.0, vy: 250.0, vcruise: 450.0, vne: 350.0, vs0: 110.0, vs1: 140.0, vfe: 215.0, vno: 320.0, ceiling: 12000.0, g_limit: 2.5, vs_limit: 3.6,
        nose: [0.0, -3.7, -12.6], main: [3.8, -3.7, 1.0], wheel_r: 0.6, compress: 0.15, steer: 40.0, brake: 0.45,
        roll_rate: 20.0, eye: [-0.55, 1.15, -15.9], len: 37.6, approach_flaps: 5, takeoff_flaps: 2, cruise_alt: 10500.0,
        model: ModelDef { len: 37.6, rad: 2.0, wing_y: -1.1, wing_z: 0.2, span: 34.0, cr: 6.2, ct: 1.6, sweep: 7.5, dihedral: 5.0, thick: 0.6, high: false,
            tail_z: 15.5, hspan: 12.4, hcr: 3.6, hct: 1.6, fin: 6.0, fcr: 5.6, fct: 2.4, engine: "wing", canopy: "liner",
            colors: ["#f7f8fa", "#2a62c9", "#0f2a5c"], wing_color: "#cfd4db", winglet: 2.3, ..ModelDef::default() },
        ..base()
    };
    vec![trainer, aero, bizjet, liner]
}

/// "#rrggbb" to linear-ish floats 0..1 (sRGB, converted by the shader)
pub fn hex(s: &str) -> [f32; 3] {
    let v = |i: usize| u8::from_str_radix(s.get(i..i + 2).unwrap_or("ff"), 16).unwrap_or(255) as f32 / 255.0;
    [v(1), v(3), v(5)]
}
